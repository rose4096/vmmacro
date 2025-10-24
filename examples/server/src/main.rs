use shared::isa::{CompilerSIMPLE, InstructionSIMPLE, RegisterSIMPLE};
use std::io::Write;
use std::net::TcpListener;

fn example_program_bytes() -> Vec<u8> {
    CompilerSIMPLE::new(
        [
            InstructionSIMPLE::IncreaseMem { imm: 0x100 },
            InstructionSIMPLE::LoadImm {
                dst: RegisterSIMPLE::R1,
                imm: 0x1001,
            },
            InstructionSIMPLE::LoadImm {
                dst: RegisterSIMPLE::R2,
                imm: 0x1002,
            },
            InstructionSIMPLE::LoadImm {
                dst: RegisterSIMPLE::R3,
                imm: 0x1003,
            },
            InstructionSIMPLE::LoadImm {
                dst: RegisterSIMPLE::R4,
                imm: 0x1004,
            },
            InstructionSIMPLE::Add {
                dst: RegisterSIMPLE::R1,
                lhs: RegisterSIMPLE::R1,
                rhs: RegisterSIMPLE::R2,
            },
            InstructionSIMPLE::Store {
                src: RegisterSIMPLE::R1,
                addr: 0x10,
            },
            InstructionSIMPLE::Load {
                dst: RegisterSIMPLE::R3,
                addr: 0x10,
            },
            InstructionSIMPLE::Add {
                dst: RegisterSIMPLE::R3,
                lhs: RegisterSIMPLE::R3,
                rhs: RegisterSIMPLE::R4,
            },
        ]
        .into(),
        // register ids
        [1, 2, 3, 4, 5],
    )
    .compile()
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:7777").unwrap();
    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                println!("sending program");
                stream
                    .write_all(example_program_bytes().as_slice())
                    .unwrap();
            }
            Err(e) => println!("conn failed: {}", e),
        }
    }
}
