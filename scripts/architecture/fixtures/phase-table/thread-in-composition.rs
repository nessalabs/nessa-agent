pub fn start() {
    std::thread::spawn(move || loop {
        std::thread::park();
    });
}
