fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=resources/icon.ico");
        println!("cargo:rerun-if-changed=build.rs");
        println!("cargo:rerun-if-changed=Cargo.toml");

        // Versión de Cargo en formato de 4 componentes para las propiedades del .exe.
        let pkg_version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        let mut parts: Vec<String> = pkg_version
            .split(['-', '+'])
            .next()
            .unwrap_or("0.0.0")
            .split('.')
            .map(|part| {
                part.parse::<u32>()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|_| "0".to_string())
            })
            .collect();
        while parts.len() < 4 {
            parts.push("0".to_string());
        }
        let file_version = parts[..4].join(".");

        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("resources/icon.ico");
        resource.set("ProductName", "Torrent+");
        resource.set("FileDescription", "Torrent+ - Cliente BitTorrent nativo");
        resource.set("CompanyName", "toddycl");
        resource.set(
            "LegalCopyright",
            "Copyright (C) 2026 toddycl (GPL-3.0-only)",
        );
        resource.set("FileVersion", &file_version);
        resource.set("ProductVersion", &file_version);
        resource.set("OriginalFilename", "Torrent+.exe");
        resource.set("InternalName", "Torrent+");
        let manifest = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.1.0.0" processorArchitecture="amd64" name="toddycl.TorrentPlus" type="win32"/>
  <description>Torrent+ - Cliente BitTorrent nativo</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>"#
        .replace("1.1.0.0", &file_version);
        resource.set_manifest(&manifest);
        if let Err(error) = resource.compile() {
            println!("cargo:warning=No se pudo incrustar el icono: {error}");
        }
    }
}
