fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=../../assets/icons/cassette.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/cassette.ico");
        res.set("ProductName", "Cassette Retro Player");
        res.set("FileDescription", "Cassette Retro Player");
        res.set("LegalCopyright", "Copyright (c) Ismael Aguilera — Apache-2.0");
        res.compile().expect("Failed to compile Windows icon & version resource");
    }
}
