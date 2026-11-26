// Incorpora o ícone e os metadados de versão ao executável do Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/rhash.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/rhash.ico")
            .set("ProductName", "rHash - Calculadora de Hash")
            .set("FileDescription", "Calculadora de Hash")
            .set("LegalCopyright", "Copyright (c) 2026 Leonidio Alves de Moraes Junior. Licença MIT.");
        res.compile().expect("falha ao incorporar o ícone ao executável");
    }
}
