use std::path::Path;

fn main() {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/src/engine/wire.generated.ts");
    std::fs::write(&out, plumbline_ffi::ts::declarations()).expect("write the wire types");
    println!("wrote {}", out.display());
}
