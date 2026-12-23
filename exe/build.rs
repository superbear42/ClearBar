fn main() {
    // 不連結 C 執行階段，直接用 start 當進入點。
    println!("cargo:rustc-link-arg-bins=-nostartfiles");
    println!("cargo:rustc-link-arg-bins=-Wl,-e,start,--subsystem,windows,--gc-sections,--dynamicbase,--nxcompat,--high-entropy-va");
    // 圖示與資訊清單：先用 windres 轉成 .o，有的話才放進去。
    let resource = concat!(env!("CARGO_MANIFEST_DIR"), "/res/app.o");
    println!("cargo:rerun-if-changed={resource}");
    if std::path::Path::new(resource).exists() {
        println!("cargo:rustc-link-arg-bins={resource}");
    }
}
