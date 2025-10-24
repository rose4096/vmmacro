use proc_macro::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::parse::{Parse, ParseStream, Result};
use syn::punctuated::Punctuated;
use syn::{
    Block, Field, Ident, Token, Type, braced, bracketed, parse_macro_input, parse_quote, token,
};

#[derive(Debug)]
struct CreateIsa {
    name: Ident,
    registers: Punctuated<Ident, Token![,]>,
    instructions: Punctuated<Instruction, Token![,]>,
}

#[derive(Debug, Clone)]
struct Instruction {
    name: Ident,
    brace_token: token::Brace,
    operands: Punctuated<InstructionOperands, Token![,]>,
    arrow_token: token::FatArrow,
    expr: Block,
}

impl ToTokens for Instruction {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        self.name.to_tokens(tokens);
        self.brace_token.surround(tokens, |tokens| {
            self.operands.to_tokens(tokens);
        });
        self.arrow_token.to_tokens(tokens);
        self.expr.to_tokens(tokens);
    }
}

impl Parse for Instruction {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = input.parse()?;

        let content;
        let brace_token = braced!(content in input);
        let operands = content.parse_terminated(InstructionOperands::parse, Token![,])?;
        let arrow_token = input.parse()?;

        Ok(Self {
            name,
            brace_token,
            operands,
            arrow_token,
            expr: input.parse()?,
        })
    }
}

#[derive(Debug, Clone)]
struct InstructionOperands {
    name: Ident,
    colon_token: Token![:],
    ty: Type,
}

impl ToTokens for InstructionOperands {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        self.name.to_tokens(tokens);
        self.colon_token.to_tokens(tokens);
        self.ty.to_tokens(tokens);
    }
}

impl Parse for InstructionOperands {
    fn parse(input: ParseStream) -> Result<Self> {
        Ok(Self {
            name: input.parse()?,
            colon_token: input.parse()?,
            ty: input.parse()?,
        })
    }
}

impl Parse for CreateIsa {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![,]>()?;

        let content;
        let _ = bracketed!(content in input);
        let registers = content.parse_terminated(Ident::parse, Token![,])?;
        input.parse::<Token![,]>()?;

        let instructions = input.parse_terminated(Instruction::parse, Token![,])?;

        Ok(Self {
            name,
            registers,
            instructions,
        })
    }
}

#[proc_macro]
pub fn create_isa(input: TokenStream) -> TokenStream {
    let isa = parse_macro_input!(input as CreateIsa);

    let register_enum = format_ident!("Register{}", isa.name);

    let encode_arms = isa.registers.iter().enumerate().map(|(i, ident)| {
        let i = i as u8 + 1u8;
        quote! { Self::#ident => #i }
    });

    let decode_arms = isa.registers.iter().enumerate().map(|(i, ident)| {
        let i = i as u8 + 1u8;
        quote! { #i => Some(#register_enum::#ident) }
    });

    let registers = isa.registers.clone();
    let registers = quote! {
        #[derive(Debug)]
        pub enum #register_enum {
            #registers
        }

        impl #register_enum {
            pub fn encode(&self) -> u8 {
                match self {
                    #(#encode_arms),*
                }
            }

            pub fn decode(&self) -> u8 {
                self.encode() - 1
            }
        }
    };

    let instructions = isa.instructions.iter().map(|inst| {
        let name = &inst.name;
        let operands = &inst.operands;

        let operands = operands.iter().map(|oper| {
            let InstructionOperands {
                name,
                colon_token,
                ty,
            } = oper;

            let ty = if ty.to_token_stream().to_string() == "Register" {
                quote! {
                    #register_enum
                }
            } else {
                quote! {
                    #ty
                }
            };

            quote! {
                #name #colon_token #ty
            }
        });

        quote! {
            #name {
                #(#operands),*
            }
        }
    });

    let instr_count = isa.instructions.len();
    let instruction_id_arg: Field = parse_quote!(instruction_ids: [u8; #instr_count]);
    let instruction_enum = format_ident!("Instruction{}", isa.name);
    let instruction_id_target = instruction_id_arg.ident.as_ref().unwrap();

    let instruction_id_map = isa.instructions.iter().enumerate().map(|(index, inst)| {
        let name = &inst.name;

        quote! {
            #instruction_enum::#name { .. } => #instruction_id_target[#index]
        }
    });

    let instruction_encode_map = isa.instructions.iter().enumerate().map(|(_, inst)| {
        let name = &inst.name;
        let operands = inst.operands.clone();
        let opcodes = operands.iter().map(|operand| operand.name.clone());

        let encode_push = operands.iter().map(|operand| {
            let name = &operand.name;

            if let Type::Path(pth) = &operand.ty {
                let ident = pth.path.get_ident().expect("not an ident");
                match ident.to_string().as_str() {
                    "u64" | "u32" | "u16" | "u8" => {
                        quote!(out.extend_from_slice(&#name.to_be_bytes()))
                    }
                    "Register" => {
                        quote!(out.push(#name.encode()))
                    }
                    _ => {
                        panic!("unsupported type")
                    }
                }
            } else {
                panic!("invalid type used in macro");
            }
        });

        quote! {
            #instruction_enum::#name { #(#opcodes),* } => {
                #(#encode_push);*
            }
        }
    });

    let instruction_decode_map = isa.instructions.iter().enumerate().map(|(index, inst)| {
        let name = &inst.name;

        let decoders = inst.operands.iter().map(|operand| {
            let name = &operand.name;

            let decode = if let Type::Path(pth) = &operand.ty {
                let ident = pth.path.get_ident().expect("not an ident");

                match ident.to_string().as_str() {
                    "u64" => {
                        quote!(self.decode_imm64())
                    }
                    "u32" => {
                        quote!(self.decode_imm32())
                    }
                    "u16" => {
                        quote!(self.decode_imm16())
                    }
                    "u8" => {
                        quote!(self.take_byte())
                    }
                    "Register" => {
                        quote!(self.decode_reg()?)
                    }
                    _ => {
                        panic!("unsupported type")
                    }
                }
            } else {
                panic!("invalid type used in macro");
            };

            quote! {
                #name: #decode
            }
        });

        quote! {
            op if op == self.instruction_ids[#index] => Some(#instruction_enum::#name {
                #(#decoders),*
            })
        }
    });

    let instructions = quote! {
        #[derive(Debug)]
        pub enum #instruction_enum {
            #(#instructions),*
        }

        impl #instruction_enum {
            pub fn id(&self, #instruction_id_arg) -> u8 {
                match self {
                    #(#instruction_id_map),*
                }
            }

            pub fn encode(&self, #instruction_id_arg) -> Vec<u8> {
                let mut out: Vec<u8> = Vec::new();

                out.push(self.id(#instruction_id_target));
                match self {
                    #(#instruction_encode_map)*
                };

                out
            }
        }
    };

    let compiler_name = format_ident!("Compiler{}", isa.name);
    let compiler = quote! {
        #[derive(Default)]
        pub struct #compiler_name {
            inst: Vec<#instruction_enum>,
            instruction_ids: [u8; #instr_count],
        }

        impl #compiler_name {
            pub fn new(inst: Vec<#instruction_enum>, instruction_ids: [u8; #instr_count]) -> Self {
                Self {
                    inst,
                    instruction_ids,
                }
            }

            pub fn compile(self) -> Vec<u8> {
                self.inst
                    .iter()
                    .map(|inst| inst.encode(self.instruction_ids))
                    .flatten()
                    .collect()
            }
        }
    };

    let register_count = isa.registers.len();
    let vm_name = format_ident!("VM{}", isa.name);

    let inst_execution = isa.instructions.iter().map(|inst| {
        let name = &inst.name;
        let operands = inst.operands.clone();
        let opcodes = operands.iter().map(|operand| operand.name.clone());
        let body = &inst.expr;

        quote! {
            #instruction_enum::#name { #(#opcodes),* } => {
                #body
            }
        }
    });

    let vm = quote! {
        #[derive(Default)]
        pub struct #vm_name {
            bytecode: Vec<u8>,
            registers: [u64; #register_count],
            memory: Vec<u8>,
            pc: usize,
            instruction_ids: [u8; #instr_count],
        }

        impl #vm_name {
            pub fn new(bytecode: Vec<u8>, instruction_ids: [u8; #instr_count]) -> Self {
                Self {
                    bytecode,
                    instruction_ids,
                    ..Default::default()
                }
            }

            fn take_pc(&mut self) -> usize {
                let og = self.pc;
                self.pc += 1;
                og
            }

            fn take_byte(&mut self) -> u8 {
                let pc = self.take_pc();
                self.bytecode[pc]
            }

            fn decode_imm64(&mut self) -> u64 {
                let mut arr: [u8; 8] = [0; 8];
                for i in 0..arr.len() {
                    arr[i] = self.take_byte();
                }

                u64::from_be_bytes(arr)
            }

            fn decode_imm32(&mut self) -> u32 {
                let mut arr: [u8; 4] = [0; 4];
                for i in 0..arr.len() {
                    arr[i] = self.take_byte();
                }

                u32::from_be_bytes(arr)
            }

            fn decode_imm16(&mut self) -> u16 {
                let mut arr: [u8; 2] = [0; 2];
                for i in 0..arr.len() {
                    arr[i] = self.take_byte();
                }

                u16::from_be_bytes(arr)
            }

            fn decode_reg(&mut self) -> Option<#register_enum> {
                match self.take_byte() {
                    #(#decode_arms),*,
                    _ => None,
                }
            }

            fn decode(&mut self) -> Option<#instruction_enum> {
                let pc = self.take_pc();

                // we are out of bytecode! yay
                if pc == self.bytecode.len() {
                    return None;
                }

                if !self.instruction_ids.contains(&self.bytecode[pc]) {
                    panic!("bad instruction")
                }

                match self.bytecode[pc] {
                    #(#instruction_decode_map),*,
                    _ => panic!("invalid bytecode"),
                }
            }

            pub fn run(&mut self) -> [u64; #register_count] {
                while let Some(instruction) = self.decode() {
                    match instruction {
                        #(#inst_execution)*
                    }
                }

                self.registers
            }
        }
    };

    let expanded = quote! {
        #registers

        #instructions

        #compiler

        #vm
    };

    TokenStream::from(expanded)
}
