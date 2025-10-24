pub mod isa {
    use vmmacro::create_isa;

    create_isa!(
        SIMPLE,
        [R1, R2, R3, R4],
        Load {dst: Register, addr: u32} => {
            self.registers[dst.decode() as usize] = u64::from_be_bytes(
                        self.memory[addr as usize..addr as usize + 8usize]
                            .try_into()
                            .unwrap(),
                    );
        },
        Store {src: Register, addr: u32} => {
            self.memory[addr as usize..addr as usize + 8usize]
                .copy_from_slice(&self.registers[src.decode() as usize].to_be_bytes());
        },
        LoadImm {dst: Register, imm: u64} => {
            self.registers[dst.decode() as usize] = imm;
        },
        Add {dst: Register, lhs: Register, rhs: Register} => {
            self.registers[dst.decode() as usize] = self.registers[lhs.decode() as usize]
                + self.registers[rhs.decode() as usize];
        },
        IncreaseMem {imm: u64} => {
            self.memory.resize(self.memory.len() + imm as usize, 0);
        },
    );
}
