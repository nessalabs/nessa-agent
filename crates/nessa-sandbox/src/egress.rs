#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DefaultHost {
    pub host: &'static str,
    pub port: u16,
}

const fn https(host: &'static str) -> DefaultHost {
    DefaultHost { host, port: 443 }
}

pub const DEFAULT_HOSTS: &[DefaultHost] = &[
    https("registry.npmjs.org"),
    https("pypi.org"),
    https("files.pythonhosted.org"),
    https("crates.io"),
    https("index.crates.io"),
    https("static.crates.io"),
    https("proxy.golang.org"),
    https("sum.golang.org"),
];
