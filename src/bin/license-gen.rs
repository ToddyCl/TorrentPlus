use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use ed25519_dalek::SigningKey;
use torrent_plus::license::{LicensePayload, LicenseTier, now_unix, sign_token};

fn keys_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".torrent-plus")
        .join("keys")
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "keygen" => keygen(),
        [cmd, tier, id, name, out] if cmd == "issue" => issue(tier, id, name, out),
        _ => {
            eprintln!("Uso:");
            eprintln!("  license-gen keygen");
            eprintln!("  license-gen issue <beta|dev> <id> <nombre> <salida.txt>");
            Ok(())
        }
    }
}

fn keygen() -> Result<()> {
    let mut rng = rand::rng();
    let signing_key = SigningKey::generate(&mut rng);
    let dir = keys_dir();
    fs::create_dir_all(&dir).context("crear carpeta de claves")?;
    fs::write(dir.join("private.key"), hex::encode(signing_key.to_bytes()))
        .context("guardar clave privada")?;

    let public_hex = hex::encode(signing_key.verifying_key().to_bytes());
    fs::create_dir_all("resources").context("crear resources")?;
    fs::write("resources/license-public-key.txt", &public_hex).context("guardar clave pública")?;

    println!("Clave privada: {}", dir.join("private.key").display());
    println!("Clave pública: resources/license-public-key.txt");
    println!("PUBLIC_KEY={public_hex}");
    Ok(())
}

fn issue(tier: &str, id: &str, name: &str, out: &str) -> Result<()> {
    let tier = match tier {
        "beta" => LicenseTier::Beta,
        "dev" => LicenseTier::Dev,
        _ => bail!("tier inválido: {tier} (usar beta o dev)"),
    };

    let private_hex = fs::read_to_string(keys_dir().join("private.key"))
        .context("leer clave privada; ejecutá primero license-gen keygen")?;
    let bytes = hex::decode(private_hex.trim()).context("clave privada no es hex")?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("la clave privada debe tener 32 bytes"))?;
    let signing_key = SigningKey::from_bytes(&arr);

    let payload = LicensePayload {
        v: 1,
        tier,
        id: id.to_string(),
        name: name.to_string(),
        issued_unix: now_unix(),
        expires_unix: None,
    };
    let token = sign_token(&signing_key, &payload)?;
    fs::write(out, format!("CLAVE: {token}\n")).context("escribir licencia")?;
    println!("Licencia {tier:?} escrita en {out}");
    Ok(())
}
