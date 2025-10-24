use shared::isa::VMSIMPLE;
use std::io::Read;
use std::net::TcpStream;

fn main() {
    let mut stream = TcpStream::connect("127.0.0.1:7777").unwrap();

    let mut vec = Vec::new();
    stream.read_to_end(&mut vec).unwrap();

    println!("got program, {:?}", vec);

    println!("result, {:#X?}", VMSIMPLE::new(vec, [1, 2, 3, 4, 5]).run());
}
