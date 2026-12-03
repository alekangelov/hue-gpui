fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/hue-gpui.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let _ = embed_resource::compile("assets/hue-gpui.rc", embed_resource::NONE);
    }
}
