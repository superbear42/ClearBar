fn main() {
    // 不連結 C 執行階段，直接用 DllMain 當進入點，體積才會小。
    println!("cargo:rustc-cdylib-link-arg=-nostartfiles");
    println!("cargo:rustc-cdylib-link-arg=-Wl,-e,DllMain,--gc-sections,--dynamicbase,--nxcompat,--high-entropy-va");
}
