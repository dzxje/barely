//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/barely.ico")
        .set_manifest_file("res/barely.manifest")
        .set("ProductName", "Barely")
        .set("FileDescription", "Barely")
        .set("CompanyName", "dzxje")
        .set("OriginalFilename", "barely.exe")
        .set("InternalName", "barely")
        .set("LegalCopyright", "Smooth contributors and dzxje, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
