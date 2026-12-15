/// Gives a DLL its file properties (Explorer's Details, a mod tool's list): whose it is, and Stroma's version, which
/// Stroma's own build passes in `STROMA_VERSION`. Included by the build scripts of the VFS's two DLLs.
fn version_info(description: &str, file: &str) {
    println!("cargo:rerun-if-env-changed=STROMA_VERSION");
    let version = std::env::var("STROMA_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let packed = version
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .chain(std::iter::repeat(0))
        .take(4)
        .fold(0, |all, part| all << 16 | part);
    let mut resource = tauri_winres::WindowsResource::new();
    resource
        .set("ProductName", "Stroma Mod Manager")
        .set("FileDescription", description)
        .set("OriginalFilename", file)
        .set("InternalName", file)
        .set("ProductVersion", &version)
        .set("FileVersion", &version)
        .set_version_info(tauri_winres::VersionInfo::PRODUCTVERSION, packed)
        .set_version_info(tauri_winres::VersionInfo::FILEVERSION, packed);
    resource.compile().expect("the Windows SDK's resource compiler runs");
}
