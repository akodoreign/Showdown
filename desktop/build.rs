fn main() -> std::io::Result<()> {
    winresource::WindowsResource::new()
        .set("ProductName", "Rokugan Showdown")
        .set("OriginalFilename", "Rokugan Showdown.exe")
        .compile()
}
