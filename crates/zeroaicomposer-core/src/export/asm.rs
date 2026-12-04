// SPDX-License-Identifier: MIT
//! Just enough of an assembler for the two little players: bytes, labels, absolute and relative references.

use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Fix {
    Abs,
    Rel,
    Low,
    High,
}

pub struct Asm {
    origin: u16,
    pub code: Vec<u8>,
    labels: HashMap<&'static str, u16>,
    fixes: Vec<(usize, &'static str, Fix)>,
}

impl Asm {
    pub fn new(origin: u16) -> Self {
        Self { origin, code: Vec::new(), labels: HashMap::new(), fixes: Vec::new() }
    }
    pub fn op(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
    }
    pub fn label(&mut self, name: &'static str) {
        let at = self.origin + self.code.len() as u16;
        assert!(self.labels.insert(name, at).is_none(), "label {name} twice");
    }
    fn refer(&mut self, opcode: u8, name: &'static str, fix: Fix) {
        self.code.push(opcode);
        self.fixes.push((self.code.len(), name, fix));
        self.code.push(0);
        if matches!(fix, Fix::Abs) {
            self.code.push(0);
        }
    }
    /// An instruction with a 16-bit address.
    pub fn abs(&mut self, opcode: u8, name: &'static str) {
        self.refer(opcode, name, Fix::Abs);
    }
    /// A relative branch.
    pub fn rel(&mut self, opcode: u8, name: &'static str) {
        self.refer(opcode, name, Fix::Rel);
    }
    /// An immediate holding one half of an address.
    pub fn low(&mut self, opcode: u8, name: &'static str) {
        self.refer(opcode, name, Fix::Low);
    }
    pub fn high(&mut self, opcode: u8, name: &'static str) {
        self.refer(opcode, name, Fix::High);
    }
    pub fn address(&self, name: &str) -> u16 {
        self.labels[name]
    }
    pub fn resolve(&mut self) {
        for &(at, name, fix) in &self.fixes {
            let target = self.labels[name];
            match fix {
                Fix::Abs => self.code[at..at + 2].copy_from_slice(&target.to_le_bytes()),
                Fix::Low => self.code[at] = target as u8,
                Fix::High => self.code[at] = (target >> 8) as u8,
                Fix::Rel => {
                    let from = i32::from(self.origin) + at as i32 + 1;
                    let d = i32::from(target) - from;
                    assert!((-128..=127).contains(&d), "branch to {name} too far");
                    self.code[at] = d as i8 as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_resolve_forwards_and_backwards() {
        let mut a = Asm::new(0x8000);
        a.label("top");
        a.abs(0x20, "end");
        a.rel(0xd0, "top");
        a.label("end");
        a.low(0xa9, "end");
        a.high(0xa9, "end");
        a.resolve();
        assert_eq!(a.code, [0x20, 0x05, 0x80, 0xd0, 0xfb, 0xa9, 0x05, 0xa9, 0x80]);
    }
}
