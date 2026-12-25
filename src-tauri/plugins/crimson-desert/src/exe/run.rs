//! Plays the game's own reader of a data table's record through, to learn what each of the record's bytes is.
//!
//! A reader gets a stream and an object to fill. Every value it reads goes through one function of the stream, and
//! each read is followed by a check that loads a message naming the field when it failed. So:
//!
//! - The stream is ours: its function table leads nowhere but here, and each read's place, size and bytes are noted.
//! - The memory is ours: what isn't in the exe or written by the code itself is zero. A function that isn't given the
//!   stream can't read from it, so it is passed over; what it would return is an empty object.
//! - After a read, the failed check is played a few instructions ahead to find the field's name ([`Machine::name`]).
//!
//! What comes out is the record as a tree ([`Node`]): the reads, in the functions that made them. Nothing here can do
//! anything outside this module; a reader that does something unknown ends in an error, never in a guess.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use iced_x86::{Code, ConditionCode, Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};

use super::{Exe, Field};

/// The most instructions one record may take.
const FUEL: u64 = 20_000_000;
/// How deep its functions may call each other.
const DEPTH: usize = 400;
/// Where things that aren't the exe's are, away from it.
const STACK: u64 = 0x10_0000_0000;
const OBJECT: u64 = 0x20_0000_0000;
const STREAM: u64 = 0x30_0000_0000;
const STREAM_TABLE: u64 = 0x31_0000_0000;
const STREAM_FUNCTIONS: u64 = 0x32_0000_0000;
/// Where the record is in memory, for the readers that look at it there.
const RECORD: u64 = 0x34_0000_0000;
const THREAD: u64 = 0x38_0000_0000;
const HEAP: u64 = 0x40_0000_0000;
/// Where the reader itself returns to.
const DONE: u64 = 0x50_0000_0000;
/// The most instructions a function that isn't given the stream may take by itself, and how deep those may call.
const ASIDE: u64 = 100_000;
const ASIDE_DEPTH: usize = 48;
/// The longest text.
const TEXT: u64 = 1 << 20;
/// How far apart empty objects are.
const APART: u64 = 0x1000_0000;
const PAGE: usize = 0x1000;

/// A part of a record: a read, or what one function read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// The field it belongs to, when the code around it names one.
    pub field: Option<Field>,
    /// Its bytes in the record.
    pub start: usize,
    /// Their end.
    pub end: usize,
    /// What the function read, part by part; None for a single read.
    pub parts: Option<Vec<Node>>,
}

/// Things by their address: looked up at every instruction, so by a hash that takes no time.
type ByAddress<T> = HashMap<u64, T, BuildHasherDefault<Spread>>;

/// The hash of an address: its bits spread over the whole number.
#[derive(Default)]
struct Spread(u64);

impl Hasher for Spread {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(byte.into());
        }
    }

    fn write_u64(&mut self, address: u64) {
        let spread = (self.0 ^ address).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = spread ^ spread >> 32;
    }
}

/// Why a reader couldn't be played through.
pub type Why = String;

/// The decoded code and the names found so far, for all records of one exe.
#[derive(Default)]
pub struct Known {
    code: ByAddress<Instruction>,
    names: ByAddress<Option<Field>>,
    /// Functions that can't be played: they are passed over.
    passed: HashSet<u64>,
}

/// Plays the reader at `reader` over `record`; the reads it made, in order.
///
/// # Errors
/// It does something this module doesn't know, or doesn't read exactly the whole record.
pub fn read(exe: &Exe, known: &mut Known, reader: u64, record: &[u8]) -> Result<Vec<Node>, Why> {
    let mut machine = Machine {
        exe,
        known,
        regs: [0; 16],
        wide: [0; 16],
        flags: Flags::default(),
        ip: reader,
        memory: ByAddress::default(),
        ahead: None,
        heap: HEAP,
        record,
        at: 0,
        undo: Vec::new(),
        aside: 0,
        frames: vec![Frame { back: DONE, start: 0, parts: Vec::new() }],
    };
    machine.set(Register::RSP, STACK);
    machine.set(Register::RCX, STREAM);
    machine.set(Register::RDX, OBJECT);
    machine.store(STREAM, 8, STREAM_TABLE.into());
    machine.store(STREAM + 0x18, 8, 0xFFFF_0000_0000); // (how deep it is, and may be)
    for i in 0..64 {
        machine.store(STREAM_TABLE + i * 8, 8, (STREAM_FUNCTIONS + i * 16).into());
    }
    machine.push(DONE);
    for _ in 0..FUEL {
        if machine.ip == DONE {
            return if machine.regs[0].trailing_zeros() >= 8 {
                Err(format!("its reader refused it at byte {}", machine.at))
            } else if machine.at == record.len() {
                Ok(machine.frames.swap_remove(0).parts)
            } else {
                Err(format!("its reader stopped at byte {} of {}", machine.at, record.len()))
            };
        }
        machine.step()?;
    }
    Err("its reader doesn't end".into())
}

/// Where in its page `at` is.
#[allow(clippy::cast_possible_truncation)] // (less than a page)
fn in_page(at: u64) -> usize {
    (at % PAGE as u64) as usize
}

#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)] // (the processor's)
struct Flags {
    zero: bool,
    sign: bool,
    carry: bool,
    over: bool,
}

/// A function being played.
struct Frame {
    /// Where it returns to.
    back: u64,
    /// Where the stream was when it was called.
    start: usize,
    parts: Vec<Node>,
}

/// What an instruction did with the control.
enum Did {
    Nothing,
    Jump(u64),
}

struct Machine<'a> {
    exe: &'a Exe,
    known: &'a mut Known,
    regs: [u64; 16],
    wide: [u128; 16],
    flags: Flags,
    ip: u64,
    memory: ByAddress<Box<[u8; PAGE]>>,
    /// While playing ahead: the bytes written there, for nothing else to see.
    ahead: Option<HashMap<u64, u8>>,
    heap: u64,
    record: &'a [u8],
    at: usize,
    frames: Vec<Frame>,
    /// While a function is tried: what its writes wrote over, to take them back.
    undo: Vec<(u64, u8)>,
    /// How many are being tried, one in the other.
    aside: usize,
}

/// Whether the function at `address` is the stream's.
fn is_stream(address: u64) -> bool {
    (STREAM_FUNCTIONS..STREAM_FUNCTIONS + PAGE as u64).contains(&address)
}

fn mask(size: usize) -> u128 {
    if size >= 16 {
        u128::MAX
    } else {
        (1 << (size * 8)) - 1
    }
}

fn sign(value: u128, size: usize) -> bool {
    value >> (size * 8 - 1) & 1 == 1
}

/// `value` of `size` bytes with its sign in all 16.
#[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // (that is what it does)
fn extended(value: u128, size: usize) -> u128 {
    let shift = 128 - size * 8;
    (((value << shift) as i128) >> shift) as u128
}

#[allow(clippy::cast_possible_truncation)]
fn low(value: u128) -> u64 {
    value as u64
}

/// A register's number, its upper half being one of the first four's second byte.
fn second_byte(register: Register) -> bool {
    matches!(register, Register::AH | Register::CH | Register::DH | Register::BH)
}

/// The register that multiplication and division use for `size` bytes, and the one for the upper half.
fn pair(size: usize) -> (Register, Register) {
    if size == 8 {
        (Register::RAX, Register::RDX)
    } else {
        (Register::EAX, Register::EDX)
    }
}

impl Machine<'_> {
    fn byte(&self, at: u64) -> u8 {
        if let Some(byte) = self.ahead.as_ref().and_then(|a| a.get(&at)) {
            return *byte;
        }
        match self.memory.get(&(at / PAGE as u64)) {
            Some(page) => page[in_page(at)],
            None if (RECORD..THREAD).contains(&at) => {
                usize::try_from(at - RECORD).ok().and_then(|at| self.record.get(at)).copied().unwrap_or_default()
            }
            None => self.exe.at(at, 1).map_or(0, |b| b[0]),
        }
    }

    fn load(&self, at: u64, size: usize) -> u128 {
        // (nearly all: within a page that was written to)
        let place = in_page(at)..in_page(at) + size;
        if self.ahead.is_none() && place.end <= PAGE {
            if let Some(page) = self.memory.get(&(at / PAGE as u64)) {
                let mut bytes = [0; 16];
                bytes[..size].copy_from_slice(&page[place]);
                return u128::from_le_bytes(bytes);
            }
        }
        (0..size).rev().fold(0, |value, i| value << 8 | u128::from(self.byte(at.wrapping_add(i as u64))))
    }

    fn store(&mut self, at: u64, size: usize, value: u128) {
        let place = in_page(at)..in_page(at) + size;
        if self.ahead.is_none() && self.aside == 0 && place.end <= PAGE {
            if let Some(page) = self.memory.get_mut(&(at / PAGE as u64)) {
                page[place].copy_from_slice(&value.to_le_bytes()[..size]);
                return;
            }
        }
        for (i, &byte) in value.to_le_bytes()[..size].iter().enumerate() {
            self.store_byte(at.wrapping_add(i as u64), byte);
        }
    }

    fn store_byte(&mut self, at: u64, byte: u8) {
        if let Some(ahead) = &mut self.ahead {
            ahead.insert(at, byte);
            return;
        }
        let exe = self.exe;
        let number = at / PAGE as u64;
        let page = self.memory.entry(number).or_insert_with(|| {
            let mut page = Box::new([0; PAGE]);
            if let Some(own) = exe.from(number * PAGE as u64) {
                let len = own.len().min(PAGE);
                page[..len].copy_from_slice(&own[..len]);
            }
            page
        });
        let place = &mut page[in_page(at)];
        if self.aside > 0 {
            self.undo.push((at, *place));
        }
        *place = byte;
    }

    fn get(&self, register: Register) -> u128 {
        if register.is_vector_register() {
            return self.wide[register.number() % 16] & mask(register.size());
        }
        if !register.is_gpr() {
            return 0; // (none, or a segment)
        }
        let full = self.regs[register.full_register().number()];
        let full = if second_byte(register) { full >> 8 } else { full };
        u128::from(full) & mask(register.size())
    }

    fn set(&mut self, register: Register, value: impl Into<u128>) {
        let value = value.into();
        if register.is_vector_register() {
            self.wide[register.number() % 16] = value;
            return;
        }
        let full = &mut self.regs[register.full_register().number()];
        let value = low(value);
        *full = match register.size() {
            1 if second_byte(register) => *full & !0xFF00 | (value & 0xFF) << 8,
            1 => *full & !0xFF | value & 0xFF,
            2 => *full & !0xFFFF | value & 0xFFFF,
            4 => value & 0xFFFF_FFFF,
            _ => value,
        };
    }

    fn address(&self, i: &Instruction) -> u64 {
        if i.is_ip_rel_memory_operand() {
            return i.ip_rel_memory_address();
        }
        let base = low(self.get(i.memory_base()));
        let index = low(self.get(i.memory_index())).wrapping_mul(i.memory_index_scale().into());
        let at = base.wrapping_add(index).wrapping_add(i.memory_displacement64());
        // (what hangs off the thread is away from everything else, and empty)
        let thread = matches!(i.segment_prefix(), Register::GS | Register::FS);
        at.wrapping_add(if thread { THREAD } else { 0 })
    }

    /// How many bytes the instruction's operand `n` has.
    fn size(i: &Instruction, n: u32) -> usize {
        let size = match i.op_kind(n) {
            OpKind::Register => i.op_register(n).size(),
            OpKind::Memory => i.memory_size().size(),
            _ if i.op0_kind() == OpKind::Register => i.op0_register().size(),
            _ if i.op0_kind() == OpKind::Memory => i.memory_size().size(),
            _ => 8,
        };
        size.clamp(1, 16)
    }

    fn value(&self, i: &Instruction, n: u32) -> u128 {
        match i.op_kind(n) {
            OpKind::Register => self.get(i.op_register(n)),
            OpKind::Memory => self.load(self.address(i), Self::size(i, n)),
            _ => u128::from(i.immediate(n)) & mask(Self::size(i, n)),
        }
    }

    fn write(&mut self, i: &Instruction, value: u128) {
        match i.op0_kind() {
            OpKind::Register => self.set(i.op0_register(), value),
            _ => self.store(self.address(i), Self::size(i, 0), value),
        }
    }

    fn push(&mut self, value: u64) {
        let top = self.regs[4].wrapping_sub(8);
        self.regs[4] = top;
        self.store(top, 8, value.into());
    }

    fn pop(&mut self) -> u64 {
        let top = self.regs[4];
        self.regs[4] = top.wrapping_add(8);
        low(self.load(top, 8))
    }

    fn holds(&self, condition: ConditionCode) -> bool {
        let Flags { zero, sign, carry, over } = self.flags;
        match condition {
            ConditionCode::o => over,
            ConditionCode::no => !over,
            ConditionCode::b => carry,
            ConditionCode::ae => !carry,
            ConditionCode::e => zero,
            ConditionCode::ne => !zero,
            ConditionCode::be => carry || zero,
            ConditionCode::a => !carry && !zero,
            ConditionCode::s => sign,
            ConditionCode::ns => !sign,
            ConditionCode::l => sign != over,
            ConditionCode::ge => sign == over,
            ConditionCode::le => zero || sign != over,
            ConditionCode::g => !zero && sign == over,
            ConditionCode::p | ConditionCode::None => false, // (only wide numbers are ever not comparable)
            ConditionCode::np => true,
        }
    }

    fn result(&mut self, value: u128, size: usize) -> u128 {
        let value = value & mask(size);
        self.flags.zero = value == 0;
        self.flags.sign = sign(value, size);
        value
    }

    fn logic(&mut self, value: u128, size: usize) -> u128 {
        self.flags.carry = false;
        self.flags.over = false;
        self.result(value, size)
    }

    fn add(&mut self, a: u128, b: u128, size: usize) -> u128 {
        self.flags.carry = a + b > mask(size);
        let value = self.result(a + b, size);
        self.flags.over = sign(a, size) == sign(b, size) && sign(a, size) != sign(value, size);
        value
    }

    fn subtract(&mut self, a: u128, b: u128, size: usize) -> u128 {
        self.flags.carry = a < b;
        let value = self.result(a.wrapping_sub(b), size);
        self.flags.over = sign(a, size) != sign(b, size) && sign(a, size) != sign(value, size);
        value
    }

    fn decode(&mut self, ip: u64) -> Result<Instruction, Why> {
        if let Some(i) = self.known.code.get(&ip) {
            return Ok(*i);
        }
        let code = self.exe.from(ip).ok_or_else(|| format!("its reader went to {ip:x}, where no code is"))?;
        let i = Decoder::with_ip(64, &code[..code.len().min(16)], ip, DecoderOptions::NONE).decode();
        if i.is_invalid() {
            return Err(format!("no code at {ip:x}"));
        }
        self.known.code.insert(ip, i);
        Ok(i)
    }

    fn step(&mut self) -> Result<(), Why> {
        let i = self.decode(self.ip)?;
        self.ip = i.next_ip();
        match i.mnemonic() {
            Mnemonic::Call => self.call(&i)?,
            Mnemonic::Ret => {
                self.ip = self.pop();
                if self.ip != DONE && self.frames.last().is_some_and(|f| f.back == self.ip) {
                    self.returned();
                }
            }
            _ => {
                if let Did::Jump(to) = self.execute(&i)? {
                    self.ip = to;
                    if is_stream(to) {
                        // (a function that ends in a read: back to its caller, which the read is then followed by)
                        self.ip = self.pop();
                        self.stream(to)?;
                        if self.frames.last().is_some_and(|f| f.back == self.ip) {
                            self.returned();
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Every instruction but calls and returns.
    #[allow(clippy::too_many_lines)] // (a line or two for each)
    fn execute(&mut self, i: &Instruction) -> Result<Did, Why> {
        use Mnemonic as M;
        let size = if i.op_count() > 0 { Self::size(i, 0) } else { 8 };
        let condition = i.condition_code();
        match i.mnemonic() {
            M::Jmp if i.op0_kind() == OpKind::NearBranch64 => return Ok(Did::Jump(i.near_branch_target())),
            M::Jmp => return Ok(Did::Jump(low(self.value(i, 0)))),
            _ if i.is_jcc_short_or_near() => {
                return Ok(if self.holds(condition) { Did::Jump(i.near_branch_target()) } else { Did::Nothing });
            }
            M::Nop | M::Prefetchnta | M::Prefetcht0 | M::Vzeroupper | M::Mfence | M::Lfence | M::Pause => {}
            M::Push => {
                let value = self.value(i, 0);
                self.push(low(value));
            }
            M::Pop => {
                let value = self.pop();
                self.write(i, value.into());
            }
            M::Lea => {
                let at = self.address(i);
                self.set(i.op0_register(), at);
            }
            M::Mov | M::Movzx => {
                let value = self.value(i, 1);
                self.write(i, value);
            }
            M::Movsx | M::Movsxd => {
                let value = extended(self.value(i, 1), Self::size(i, 1));
                self.write(i, value & mask(size));
            }
            M::Cdqe => self.set(Register::RAX, extended(self.get(Register::EAX), 4)),
            M::Cdq => self.set(Register::EDX, if sign(self.get(Register::EAX), 4) { u32::MAX } else { 0 }),
            M::Cqo => self.set(Register::RDX, if sign(self.get(Register::RAX), 8) { u64::MAX } else { 0 }),
            _ if condition != ConditionCode::None => {
                // (setcc, cmovcc)
                let holds = self.holds(condition);
                let value = if i.op_count() == 1 { holds.into() } else { self.value(i, u32::from(holds)) };
                self.write(i, value);
            }
            M::Xor | M::And | M::Or | M::Test => {
                let (a, b) = (self.value(i, 0), self.value(i, 1));
                let value = match i.mnemonic() {
                    M::Xor => a ^ b,
                    M::Or => a | b,
                    _ => a & b,
                };
                let value = self.logic(value, size);
                if i.mnemonic() != M::Test {
                    self.write(i, value);
                }
            }
            M::Add | M::Adc => {
                let more = i.mnemonic() == M::Adc && self.flags.carry;
                let value = self.add(self.value(i, 0), self.value(i, 1) + u128::from(more), size);
                self.write(i, value);
            }
            M::Sub | M::Cmp | M::Sbb => {
                let more = i.mnemonic() == M::Sbb && self.flags.carry;
                let value = self.subtract(self.value(i, 0), self.value(i, 1) + u128::from(more), size);
                if i.mnemonic() != M::Cmp {
                    self.write(i, value);
                }
            }
            M::Inc | M::Dec => {
                let carry = self.flags.carry;
                let a = self.value(i, 0);
                let value = if i.mnemonic() == M::Inc { self.add(a, 1, size) } else { self.subtract(a, 1, size) };
                self.flags.carry = carry;
                self.write(i, value);
            }
            M::Neg => {
                let value = self.subtract(0, self.value(i, 0), size);
                self.write(i, value);
            }
            M::Not => {
                let value = !self.value(i, 0) & mask(size);
                self.write(i, value);
            }
            M::Shl | M::Shr | M::Sar | M::Rol | M::Ror => {
                let a = self.value(i, 0);
                let by = low(self.value(i, 1)) & if size == 8 { 63 } else { 31 };
                let bits = size as u64 * 8;
                let value = match i.mnemonic() {
                    _ if by == 0 => a,
                    M::Shl => a << by,
                    M::Shr => a >> by,
                    // (the sign fills more than the size's bits, which the mask takes off)
                    M::Sar => extended(a, size) >> by,
                    M::Rol => a << (by % bits) | a >> (bits - by % bits),
                    _ => a >> (by % bits) | a << (bits - by % bits),
                };
                let value = if by == 0 { a } else { self.logic(value, size) };
                self.write(i, value);
            }
            M::Imul if i.op_count() > 1 => {
                let of = |n: u32| extended(self.value(i, n), Self::size(i, n));
                let value = of(i.op_count() - 2).wrapping_mul(of(i.op_count() - 1));
                self.write(i, value & mask(size));
            }
            M::Mul if size >= 4 => {
                let (a, d) = pair(size);
                let value = self.get(a) * self.value(i, 0);
                self.set(a, value & mask(size));
                self.set(d, value >> (size * 8));
            }
            M::Div if size >= 4 => {
                let (a, d) = pair(size);
                let all = self.get(d) << (size * 8) | self.get(a);
                let by = self.value(i, 0);
                let value = all.checked_div(by).ok_or_else(|| format!("a division by zero at {:x}", i.ip()))?;
                self.set(a, value & mask(size));
                self.set(d, all % by);
            }
            M::Bt => self.flags.carry = self.value(i, 0) >> (low(self.value(i, 1)) % (size as u64 * 8)) & 1 == 1,
            M::Bsr | M::Bsf | M::Tzcnt => {
                let a = low(self.value(i, 1));
                self.flags.zero = a == 0;
                let value = if i.mnemonic() == M::Bsr { (a | 1).ilog2() } else { a.trailing_zeros() };
                self.set(i.op0_register(), value);
            }
            M::Xchg | M::Xadd => {
                let (a, b) = (self.value(i, 0), self.value(i, 1));
                let value = if i.mnemonic() == M::Xadd { self.add(a, b, size) } else { b };
                self.write(i, value);
                self.set(i.op1_register(), a);
            }
            M::Cmpxchg => {
                let a = self.value(i, 0);
                let own = [Register::AL, Register::AX, Register::EAX, Register::RAX][size.ilog2() as usize];
                self.subtract(self.get(own), a, size);
                if self.flags.zero {
                    let new = self.value(i, 1);
                    self.write(i, new);
                } else {
                    self.set(own, a);
                }
            }
            M::Stosb | M::Stosd | M::Stosq | M::Movsb | M::Movsq => self.string(i)?,
            _ => self.wide(i)?,
        }
        Ok(Did::Nothing)
    }

    /// `rep stos` and `rep movs`.
    fn string(&mut self, i: &Instruction) -> Result<(), Why> {
        let size = match i.code() {
            Code::Stosq_m64_RAX | Code::Movsq_m64_m64 => 8,
            Code::Stosd_m32_EAX => 4,
            _ => 1,
        };
        let count = if i.has_rep_prefix() { std::mem::take(&mut self.regs[1]) } else { 1 };
        if count > 1 << 16 {
            return Err(format!("{count} values filled at {:x}", i.ip()));
        }
        let copies = matches!(i.mnemonic(), Mnemonic::Movsb | Mnemonic::Movsq);
        for _ in 0..count {
            let value = if copies { self.load(self.regs[6], size) } else { self.regs[0].into() };
            self.store(self.regs[7], size, value);
            self.regs[7] += size as u64;
            self.regs[6] += if copies { size as u64 } else { 0 };
        }
        Ok(())
    }

    /// Moves through the wide registers (their lower 16 bytes; the rest is zero). What is calculated in them is zero,
    /// as it never says what is read.
    fn wide(&mut self, i: &Instruction) -> Result<(), Why> {
        use Mnemonic as M;
        match i.mnemonic() {
            M::Movss
            | M::Movsd
            | M::Movaps
            | M::Movups
            | M::Movd
            | M::Movq
            | M::Movdqa
            | M::Movdqu
            | M::Vmovss
            | M::Vmovsd
            | M::Vmovaps
            | M::Vmovups
            | M::Vmovd
            | M::Vmovq
            | M::Vmovdqa
            | M::Vmovdqu
                if i.op_count() == 2 =>
            {
                if i.op0_kind() == OpKind::Memory && i.memory_size().size() == 32 {
                    self.store(self.address(i).wrapping_add(16), 16, 0);
                }
                let value = self.value(i, 1);
                self.write(i, value);
            }
            M::Vucomiss | M::Vcomiss | M::Vucomisd | M::Vcomisd | M::Ucomiss | M::Comiss | M::Ucomisd | M::Comisd => {
                self.flags = Flags { zero: true, ..Flags::default() };
            }
            M::Vcvttss2si | M::Cvttss2si | M::Vcvttsd2si | M::Cvttsd2si => self.set(i.op0_register(), 0u128),
            _ if i.op_count() > 0 && i.op0_register().is_vector_register() => self.set(i.op0_register(), 0u128),
            _ => return Err(format!("an unknown instruction at {:x} ({:?})", i.ip(), i.mnemonic())),
        }
        Ok(())
    }

    /// A call: a read when it is the stream's, followed when the function gets the stream, else passed over.
    fn call(&mut self, i: &Instruction) -> Result<(), Why> {
        let target = if i.op0_kind() == OpKind::NearBranch64 { i.near_branch_target() } else { low(self.value(i, 0)) };
        let given = [1, 2, 8, 9].map(|r| self.regs[r]);
        if is_stream(target) {
            return self.stream(target);
        }
        if !self.exe.is_code(target) {
            if self.text(target) {
                return Ok(());
            }
            // (Windows, or nothing: what asks it is passed over as a whole, which makes new memory of an allocator)
            return if self.aside > 0 {
                Err(format!("a call out of the exe at {:x}", i.ip()))
            } else {
                self.pass_over()
            };
        }
        if given.contains(&STREAM) {
            if self.frames.len() > DEPTH {
                return Err(format!("its reader goes too deep at byte {}", self.at));
            }
            self.frames.push(Frame { back: self.ip, start: self.at, parts: Vec::new() });
            self.push(self.ip);
            self.ip = target;
        } else if self.known.passed.contains(&target) || !self.aside(target) {
            self.known.passed.insert(target);
            return self.pass_over();
        }
        Ok(())
    }

    /// The C runtime's functions for text, which the game has from Windows: without them every text would be the same
    /// empty one. Whether `target` is one; it is done then.
    fn text(&mut self, target: u64) -> bool {
        let [to, from, all] = [1, 2, 8].map(|r: usize| self.regs[r]);
        match self.exe.import(target) {
            Some(b"strlen") => {
                let len = (0..TEXT).find(|n| self.byte(to.wrapping_add(*n)) == 0);
                self.regs[0] = len.unwrap_or(TEXT);
            }
            Some(b"strncpy_s") => {
                // (its second is how much there is room for, its third the text)
                let len = (0..from.min(TEXT)).find(|n| self.byte(all.wrapping_add(*n)) == 0).unwrap_or_default();
                self.copy(to, all, len);
                self.store_byte(to.wrapping_add(len), 0);
                self.regs[0] = 0;
            }
            Some(b"memcpy" | b"memmove") if all <= TEXT => {
                self.copy(to, from, all);
                self.regs[0] = to;
            }
            _ => return false,
        }
        true
    }

    fn copy(&mut self, to: u64, from: u64, len: u64) {
        let bytes: Vec<u8> = (0..len).map(|n| self.byte(from.wrapping_add(n))).collect();
        for (n, byte) in bytes.into_iter().enumerate() {
            self.store_byte(to.wrapping_add(n as u64), byte);
        }
    }

    /// A call to something unknown: it answers with an empty object.
    #[allow(clippy::unnecessary_wraps)]
    fn pass_over(&mut self) -> Result<(), Why> {
        self.heap += APART;
        self.regs[0] = self.heap; // (an address, which also is true)
        Ok(())
    }

    /// Plays a function that isn't given the stream (it may make the object that is read next). Whether that worked:
    /// if not, nothing of it stays.
    fn aside(&mut self, target: u64) -> bool {
        if self.aside >= ASIDE_DEPTH {
            return false;
        }
        let before = (self.regs, self.wide, self.flags, self.ip, self.at, self.frames.len());
        let (back, top, undo) = (self.ip, self.regs[4], self.undo.len());
        self.aside += 1;
        self.push(back);
        self.ip = target;
        let mut worked = false;
        for _ in 0..ASIDE {
            if self.step().is_err() {
                break;
            }
            if self.ip == back && self.regs[4] == top {
                worked = true;
                break;
            }
        }
        self.aside -= 1;
        if !worked {
            for (at, byte) in self.undo.split_off(undo).into_iter().rev() {
                if let Some(page) = self.memory.get_mut(&(at / PAGE as u64)) {
                    page[in_page(at)] = byte;
                }
            }
            (self.regs, self.wide, self.flags, self.ip, self.at, _) = before;
            self.frames.truncate(before.5);
        }
        if self.aside == 0 {
            self.undo.clear();
        }
        worked
    }

    /// The stream's function at `target`: where it is, a step over some bytes, or a read of some.
    fn stream(&mut self, target: u64) -> Result<(), Why> {
        let (into, size) = match (target - STREAM_FUNCTIONS) / 16 {
            3 => {
                self.regs[0] = RECORD + self.at as u64;
                return Ok(());
            }
            4 => (None, self.regs[2]),
            5 => (Some(self.regs[2]), self.regs[8]),
            other => return Err(format!("its reader asks the stream's function {other}, which isn't known")),
        };
        let (start, size) = (self.at, size & 0xFFFF_FFFF);
        let end = usize::try_from(size).ok().and_then(|size| start.checked_add(size));
        let Some((end, bytes)) = end.and_then(|end| Some((end, self.record.get(start..end)?))) else {
            return Err(format!("its reader wants {size} bytes at byte {start} of {}", self.record.len()));
        };
        if let Some(into) = into {
            for (i, &byte) in bytes.iter().enumerate() {
                self.store_byte(into.wrapping_add(i as u64), byte);
            }
        }
        self.at = end;
        if start != end {
            self.note(start, None);
        }
        self.regs[0] = 1;
        Ok(())
    }

    /// The function called last returned.
    fn returned(&mut self) {
        let Some(frame) = self.frames.pop() else { return };
        if frame.start != self.at {
            self.note(frame.start, Some(frame.parts));
        }
    }

    fn note(&mut self, start: usize, parts: Option<Vec<Node>>) {
        let node = Node { field: self.name(), start, end: self.at, parts };
        if let Some(frame) = self.frames.last_mut() {
            frame.parts.push(node);
        }
    }

    /// The field the read that just ended is for: the message the code here loads when it failed.
    fn name(&mut self) -> Option<Field> {
        let site = self.ip;
        if let Some(name) = self.known.names.get(&site) {
            return name.clone();
        }
        let before = (self.regs, self.wide, self.flags);
        self.ahead = Some(HashMap::new());
        self.regs[0] = 0;
        let mut name = None;
        for _ in 0..60 {
            let Ok(i) = self.decode(self.ip) else { break };
            if i.mnemonic() == Mnemonic::Lea && i.is_ip_rel_memory_operand() {
                name = self.exe.message(i.ip_rel_memory_address()).cloned();
            }
            // (what is called on the way, unless it may read on, prepares the message or clears things up)
            let reads = self.regs[1] == STREAM || i.op0_kind() != OpKind::NearBranch64;
            if name.is_some() || i.mnemonic() == Mnemonic::Ret || i.mnemonic() == Mnemonic::Call && reads {
                break;
            }
            self.ip = i.next_ip();
            if i.mnemonic() == Mnemonic::Call {
                continue;
            }
            match self.execute(&i) {
                Ok(Did::Jump(to)) => self.ip = to,
                Ok(Did::Nothing) => {}
                Err(_) => break,
            }
        }
        (self.regs, self.wide, self.flags) = before;
        self.ahead = None;
        self.ip = site;
        self.known.names.insert(site, name.clone());
        name
    }
}
