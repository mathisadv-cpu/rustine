fn main() {
    println!("cargo:rerun-if-changed=assets");
    slint_build::compile("ui/app.slint").unwrap();
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/rustine.ico");
    res.set("ProductName", "Rustine");
    res.set("FileDescription", "Rustine");
    res.set("LegalCopyright", "Licence MIT");
    res.compile().unwrap();
}
