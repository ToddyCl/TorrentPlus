use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bendy::decoding::{Decoder, FromBencode};
use bendy::encoding::{Encoder, ToBencode};
use bendy::value::Value;
use sha1::{Digest, Sha1};
use walkdir::WalkDir;

use super::types::EngineError;

#[derive(Debug, Clone)]
pub struct CreateTorrentOptions {
    pub sources: Vec<PathBuf>,
    pub output_path: PathBuf,
    pub piece_length: u64,
    pub trackers: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CreateTorrentResult {
    pub output_path: PathBuf,
    pub info_hash: String,
    pub magnet_uri: String,
    pub total_size: u64,
    pub total_pieces: u64,
    pub piece_length: u64,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct TorrentMetadata {
    pub info_hash: String,
    pub name: String,
    pub total_size: u64,
    pub files: Vec<String>,
    pub is_single_file: bool,
}

#[derive(Debug)]
struct SourceFile {
    absolute: PathBuf,
    relative: PathBuf,
    length: u64,
}

pub fn create_torrent(options: CreateTorrentOptions) -> Result<CreateTorrentResult, EngineError> {
    if options.sources.is_empty() {
        return Err(EngineError::InvalidInput(
            "Selecciona al menos un archivo o carpeta.".to_string(),
        ));
    }
    if options.piece_length < 16 * 1024 {
        return Err(EngineError::InvalidInput(
            "El tamaño de pieza debe ser de al menos 16 KiB.".to_string(),
        ));
    }

    let name = package_name(&options.sources)?;
    let files = collect_files(&options.sources)?;
    let total_size = files.iter().map(|file| file.length).sum::<u64>();
    let is_single_source_file = options.sources.len() == 1 && options.sources[0].is_file();
    let pieces = hash_pieces(&files, options.piece_length)?;
    let total_pieces = if total_size == 0 {
        0
    } else {
        (total_size + options.piece_length - 1) / options.piece_length
    };

    let mut info = dict();
    insert_bytes(&mut info, "name", name.as_bytes());
    info.insert(
        key("piece length"),
        Value::Integer(options.piece_length as i64),
    );
    insert_bytes(&mut info, "pieces", &pieces);
    if is_single_source_file {
        info.insert(key("length"), Value::Integer(total_size as i64));
    } else {
        let file_values = files
            .iter()
            .map(|file| {
                let mut entry = dict();
                entry.insert(key("length"), Value::Integer(file.length as i64));
                let path = file
                    .relative
                    .components()
                    .map(|part| {
                        Value::Bytes(Cow::Owned(
                            part.as_os_str().to_string_lossy().as_bytes().to_vec(),
                        ))
                    })
                    .collect::<Vec<_>>();
                entry.insert(key("path"), Value::List(path));
                Value::Dict(entry)
            })
            .collect::<Vec<_>>();
        info.insert(key("files"), Value::List(file_values));
    }

    let info_value = Value::Dict(info);
    let info_bytes = encode_bencode(&info_value)?;
    let info_hash = hex::encode(Sha1::digest(&info_bytes));
    let mut root = dict();
    if let Some(first) = options.trackers.first() {
        insert_bytes(&mut root, "announce", first.as_bytes());
    }
    root.insert(
        key("announce-list"),
        Value::List(
            options
                .trackers
                .iter()
                .map(|tracker| {
                    Value::List(vec![Value::Bytes(Cow::Owned(tracker.as_bytes().to_vec()))])
                })
                .collect(),
        ),
    );
    insert_bytes(&mut root, "created by", b"Torrent+ 1.1 Beta");
    root.insert(
        key("creation date"),
        Value::Integer(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_secs() as i64)
                .unwrap_or(0),
        ),
    );
    root.insert(key("info"), info_value);
    let torrent_bytes = encode_bencode(&Value::Dict(root))?;
    if let Some(parent) = options.output_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&options.output_path, torrent_bytes)?;

    let mut magnet_uri = format!(
        "magnet:?xt=urn:btih:{info_hash}&dn={}",
        urlencoding::encode(&name)
    );
    for tracker in &options.trackers {
        magnet_uri.push_str(&format!("&tr={}", urlencoding::encode(tracker)));
    }

    Ok(CreateTorrentResult {
        output_path: options.output_path,
        info_hash,
        magnet_uri,
        total_size,
        total_pieces,
        piece_length: options.piece_length,
        name,
    })
}

pub fn parse_torrent(bytes: &[u8]) -> Result<TorrentMetadata, EngineError> {
    let mut decoder = Decoder::new(bytes).with_max_depth(32);
    let object = decoder
        .next_object()
        .map_err(|error| EngineError::InvalidInput(error.to_string()))?
        .ok_or_else(|| EngineError::InvalidInput("Torrent vacío.".to_string()))?;
    let root = Value::decode_bencode_object(object)
        .map_err(|error| EngineError::InvalidInput(error.to_string()))?;
    let info = get_dict_value(&root, b"info")
        .ok_or_else(|| EngineError::InvalidInput("Falta el diccionario info.".to_string()))?;
    let info_bytes = encode_bencode(&info)?;
    let info_hash = hex::encode(Sha1::digest(&info_bytes));
    let name = get_bytes(&info, b"name")
        .map(|value| String::from_utf8_lossy(value).into_owned())
        .unwrap_or_else(|| "Descarga Torrent".to_string());

    if let Some(length) = get_integer(&info, b"length") {
        return Ok(TorrentMetadata {
            info_hash,
            name: name.clone(),
            total_size: length.max(0) as u64,
            files: vec![name],
            is_single_file: true,
        });
    }

    let mut total_size = 0u64;
    let mut files = Vec::new();
    if let Some(Value::List(entries)) = get_dict_value(&info, b"files") {
        for entry in entries {
            let length = get_integer(entry, b"length").unwrap_or(0).max(0) as u64;
            total_size = total_size.saturating_add(length);
            if let Some(Value::List(parts)) = get_dict_value(entry, b"path") {
                let path = parts
                    .iter()
                    .filter_map(|part| match part {
                        Value::Bytes(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                if !path.is_empty() {
                    files.push(path);
                }
            }
        }
    }
    let is_single_file = files.len() == 1 && !files[0].contains('/');
    Ok(TorrentMetadata {
        info_hash,
        name,
        total_size,
        files,
        is_single_file,
    })
}

fn package_name(sources: &[PathBuf]) -> Result<String, EngineError> {
    let first = sources
        .first()
        .ok_or_else(|| EngineError::InvalidInput("Sin archivos de origen.".to_string()))?;
    if sources.len() == 1 {
        return first
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string)
            .ok_or_else(|| EngineError::InvalidInput("Nombre de paquete inválido.".to_string()));
    }
    Ok(first
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .unwrap_or("MiPaquete")
        .to_string())
}

fn collect_files(sources: &[PathBuf]) -> Result<Vec<SourceFile>, EngineError> {
    let mut files = Vec::new();
    for source in sources {
        if source.is_file() {
            let relative = if sources.len() == 1 {
                source
                    .file_name()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("archivo"))
            } else {
                source
                    .file_name()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("archivo"))
            };
            files.push(SourceFile {
                absolute: source.clone(),
                relative,
                length: fs::metadata(source)?.len(),
            });
        } else if source.is_dir() {
            let prefix = if sources.len() > 1 {
                source.file_name().map(PathBuf::from)
            } else {
                None
            };
            for entry in WalkDir::new(source).follow_links(false) {
                let entry = entry.map_err(|error| EngineError::InvalidInput(error.to_string()))?;
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                let relative = path.strip_prefix(source).unwrap_or(path);
                files.push(SourceFile {
                    absolute: path.to_path_buf(),
                    relative: prefix
                        .as_ref()
                        .map(|prefix| prefix.join(relative))
                        .unwrap_or_else(|| relative.to_path_buf()),
                    length: entry
                        .metadata()
                        .map_err(|error| EngineError::InvalidInput(error.to_string()))?
                        .len(),
                });
            }
        } else {
            return Err(EngineError::InvalidInput(format!(
                "No existe el origen: {}",
                source.display()
            )));
        }
    }
    files.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(files)
}

fn hash_pieces(files: &[SourceFile], piece_length: u64) -> Result<Vec<u8>, EngineError> {
    let mut pieces = Vec::new();
    let mut current = Vec::with_capacity(piece_length as usize);
    let mut buffer = [0u8; 64 * 1024];

    for file in files {
        let mut reader = fs::File::open(&file.absolute)?;
        loop {
            let count = reader.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            current.extend_from_slice(&buffer[..count]);
            while current.len() as u64 >= piece_length {
                let remainder = current.split_off(piece_length as usize);
                pieces.extend_from_slice(&Sha1::digest(&current));
                current = remainder;
            }
        }
    }
    if !current.is_empty() {
        pieces.extend_from_slice(&Sha1::digest(&current));
    }
    Ok(pieces)
}

fn encode_bencode(value: &Value) -> Result<Vec<u8>, EngineError> {
    let mut encoder = Encoder::new().with_max_depth(32);
    encoder
        .emit_with(|single| value.encode(single))
        .map_err(|error| EngineError::InvalidInput(error.to_string()))?;
    encoder
        .get_output()
        .map_err(|error| EngineError::InvalidInput(error.to_string()))
}

type Dict = BTreeMap<Cow<'static, [u8]>, Value<'static>>;

fn dict() -> Dict {
    BTreeMap::new()
}

fn key(value: &str) -> Cow<'static, [u8]> {
    Cow::Owned(value.as_bytes().to_vec())
}

fn insert_bytes(dict: &mut Dict, name: &str, value: &[u8]) {
    dict.insert(key(name), Value::Bytes(Cow::Owned(value.to_vec())));
}

fn get_dict_value<'a>(value: &'a Value, key: &[u8]) -> Option<&'a Value<'a>> {
    match value {
        Value::Dict(dict) => dict.get(key),
        _ => None,
    }
}

fn get_bytes<'a>(value: &'a Value, key: &[u8]) -> Option<&'a [u8]> {
    match get_dict_value(value, key) {
        Some(Value::Bytes(bytes)) => Some(bytes),
        _ => None,
    }
}

fn get_integer(value: &Value, key: &[u8]) -> Option<i64> {
    match get_dict_value(value, key) {
        Some(Value::Integer(integer)) => Some(*integer),
        _ => None,
    }
}
