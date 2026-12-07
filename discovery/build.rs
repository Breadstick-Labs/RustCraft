fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=proto/directory.proto");
    let schema = protox::compile(["proto/directory.proto"], ["proto"])?;
    tonic_prost_build::configure().compile_fds(schema)?;
    Ok(())
}
