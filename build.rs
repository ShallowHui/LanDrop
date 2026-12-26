fn main() {
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");
    println!("cargo:rerun-if-changed=web/index.html");
    println!("cargo:rerun-if-changed=web/styles.css");
    println!("cargo:rerun-if-changed=web/app.js");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        let icon_path = std::path::Path::new("assets/icons/icon.ico");
        if icon_path.exists() {
            res.set_icon(icon_path.to_str().unwrap_or("assets/icons/icon.ico"));
        }
        res.set("ProductName", "LanDrop");
        res.set("FileDescription", "LanDrop 局域网文件传输助手");
        if let Err(err) = res.compile() {
            println!("cargo:warning=编译 Windows 资源失败: {err}");
        }
    }
}
