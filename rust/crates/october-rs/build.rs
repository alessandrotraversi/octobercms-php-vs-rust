fn main() {
    // Migrations are embedded at compile time; new files must trigger a rebuild.
    println!("cargo::rerun-if-changed=src/framework/database/migrations");
    println!("cargo::rerun-if-changed=../../../shared/seed/demo-posts.json");
}
