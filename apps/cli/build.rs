// The build's version, named at run time by main.rs (#1633).
mod version {
    include!("../../crates/net/build_version.rs");
}

fn main() {
    version::emit();
}
