// Cargo sees a change to a file this crate embeds, but not a new file in its folders.
fn main() {
    println!("cargo::rerun-if-changed=packages/");
    println!("cargo::rerun-if-changed=worlds/");
}
