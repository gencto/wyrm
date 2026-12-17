//! IEC 60870-5-101/104 application service data units with the sizes of
//! IEC 104 (cause of transmission 2 octets, common address 2, information
//! object address 3).
//!
//! ```text
//! type id | VSQ (SQ, count) | COT (cause, P/N, T) | originator | CA (LE) |
//! objects: IOA (3 LE) | element | [time tag]      SQ = 0: an IOA per object
//!          IOA | element | element …              SQ = 1: consecutive IOAs
//! ```

use crate::time::Cp56;

wyrm_core::wire_enum! {
    /// The types of ASDU this link reads and writes.
    pub enum TypeId {
        MSpNa1 = 1 => "M_SP_NA_1",
        MSpTa1 = 2 => "M_SP_TA_1",
        MDpNa1 = 3 => "M_DP_NA_1",
        MDpTa1 = 4 => "M_DP_TA_1",
        MStNa1 = 5 => "M_ST_NA_1",
        MStTa1 = 6 => "M_ST_TA_1",
        MBoNa1 = 7 => "M_BO_NA_1",
        MBoTa1 = 8 => "M_BO_TA_1",
        MMeNa1 = 9 => "M_ME_NA_1",
        MMeTa1 = 10 => "M_ME_TA_1",
        MMeNb1 = 11 => "M_ME_NB_1",
        MMeTb1 = 12 => "M_ME_TB_1",
        MMeNc1 = 13 => "M_ME_NC_1",
        MMeTc1 = 14 => "M_ME_TC_1",
        MItNa1 = 15 => "M_IT_NA_1",
        MItTa1 = 16 => "M_IT_TA_1",
        MMeNd1 = 21 => "M_ME_ND_1",
        MSpTb1 = 30 => "M_SP_TB_1",
        MDpTb1 = 31 => "M_DP_TB_1",
        MStTb1 = 32 => "M_ST_TB_1",
        MBoTb1 = 33 => "M_BO_TB_1",
        MMeTd1 = 34 => "M_ME_TD_1",
        MMeTe1 = 35 => "M_ME_TE_1",
        MMeTf1 = 36 => "M_ME_TF_1",
        MItTb1 = 37 => "M_IT_TB_1",
        CScNa1 = 45 => "C_SC_NA_1",
        CDcNa1 = 46 => "C_DC_NA_1",
        CRcNa1 = 47 => "C_RC_NA_1",
        CSeNa1 = 48 => "C_SE_NA_1",
        CSeNb1 = 49 => "C_SE_NB_1",
        CSeNc1 = 50 => "C_SE_NC_1",
        CBoNa1 = 51 => "C_BO_NA_1",
        CScTa1 = 58 => "C_SC_TA_1",
        CDcTa1 = 59 => "C_DC_TA_1",
        CRcTa1 = 60 => "C_RC_TA_1",
        CSeTa1 = 61 => "C_SE_TA_1",
        CSeTb1 = 62 => "C_SE_TB_1",
        CSeTc1 = 63 => "C_SE_TC_1",
        CBoTa1 = 64 => "C_BO_TA_1",
        MEiNa1 = 70 => "M_EI_NA_1",
        CIcNa1 = 100 => "C_IC_NA_1",
        CCiNa1 = 101 => "C_CI_NA_1",
        CRdNa1 = 102 => "C_RD_NA_1",
        CCsNa1 = 103 => "C_CS_NA_1",
        CRpNa1 = 105 => "C_RP_NA_1",
        CTsTa1 = 107 => "C_TS_TA_1",
    }
}

wyrm_core::wire_enum! {
    /// Causes of transmission (the low six bits of the COT octet).
    pub enum Cause {
        Periodic = 1 => "periodic",
        Background = 2 => "background",
        Spontaneous = 3 => "spontaneous",
        Initialized = 4 => "initialized",
        Request = 5 => "request",
        Activation = 6 => "activation",
        ActivationCon = 7 => "activation confirmation",
        Deactivation = 8 => "deactivation",
        DeactivationCon = 9 => "deactivation confirmation",
        ActivationTerm = 10 => "activation termination",
        ReturnRemote = 11 => "return information, remote command",
        ReturnLocal = 12 => "return information, local command",
        File = 13 => "file transfer",
        Interrogated = 20 => "interrogated by station interrogation",
        Group1 = 21 => "interrogated by group 1",
        Group2 = 22 => "interrogated by group 2",
        Group3 = 23 => "interrogated by group 3",
        Group4 = 24 => "interrogated by group 4",
        Group5 = 25 => "interrogated by group 5",
        Group6 = 26 => "interrogated by group 6",
        Group7 = 27 => "interrogated by group 7",
        Group8 = 28 => "interrogated by group 8",
        Group9 = 29 => "interrogated by group 9",
        Group10 = 30 => "interrogated by group 10",
        Group11 = 31 => "interrogated by group 11",
        Group12 = 32 => "interrogated by group 12",
        Group13 = 33 => "interrogated by group 13",
        Group14 = 34 => "interrogated by group 14",
        Group15 = 35 => "interrogated by group 15",
        Group16 = 36 => "interrogated by group 16",
        CounterGeneral = 37 => "requested by general counter request",
        Counter1 = 38 => "requested by group 1 counter request",
        Counter2 = 39 => "requested by group 2 counter request",
        Counter3 = 40 => "requested by group 3 counter request",
        Counter4 = 41 => "requested by group 4 counter request",
        UnknownType = 44 => "unknown type identification",
        UnknownCause = 45 => "unknown cause of transmission",
        UnknownCa = 46 => "unknown common address of ASDU",
        UnknownIoa = 47 => "unknown information object address",
    }
}

impl Cause {
    /// An answer of an interrogation (station, group or counter).
    pub fn interrogated(self) -> bool {
        (20..=41).contains(&self.code())
    }

    /// The station refused what it was asked (COT 44–47).
    pub fn unknown(self) -> bool {
        (44..=47).contains(&self.code())
    }
}

/// The cause of transmission field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cot {
    pub cause: Cause,
    /// P/N: a negative confirmation.
    pub negative: bool,
    /// T: a test.
    pub test: bool,
    pub originator: u8,
}

impl Cot {
    pub fn new(cause: Cause, originator: u8) -> Cot {
        Cot {
            cause,
            negative: false,
            test: false,
            originator,
        }
    }
}

/// Quality flags, one bit each whatever octet they came in (IEC 101
/// §7.2.6.1–.4 put IV, NT, SB, BL and the counter's CA/CY at different
/// bits of SIQ, DIQ, QDS and BCR).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Quality(u8);

impl Quality {
    pub const GOOD: Quality = Quality(0);
    pub const IV: Quality = Quality(0x01);
    pub const NT: Quality = Quality(0x02);
    pub const SB: Quality = Quality(0x04);
    pub const BL: Quality = Quality(0x08);
    pub const OV: Quality = Quality(0x10);
    /// Counter: carry (overflow in the period).
    pub const CY: Quality = Quality(0x20);
    /// Counter: adjusted.
    pub const CA: Quality = Quality(0x40);

    const NAMES: [(Quality, &'static str); 7] = [
        (Quality::IV, "IV"),
        (Quality::NT, "NT"),
        (Quality::SB, "SB"),
        (Quality::BL, "BL"),
        (Quality::OV, "OV"),
        (Quality::CY, "CY"),
        (Quality::CA, "CA"),
    ];

    pub fn contains(self, q: Quality) -> bool {
        self.0 & q.0 == q.0
    }

    pub fn with(self, q: Quality) -> Quality {
        Quality(self.0 | q.0)
    }

    /// Invalid or not topical: the value is not to be trusted.
    pub fn bad(self) -> bool {
        self.contains(Quality::IV) || self.contains(Quality::NT)
    }

    /// The flags set, by name (`IV, NT`).
    pub fn text(self) -> String {
        Quality::NAMES
            .iter()
            .filter(|(q, _)| self.contains(*q))
            .map(|(_, n)| *n)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// From the IV/NT/SB/BL bits of SIQ, DIQ and QDS (and OV of QDS).
    fn from_qds(o: u8) -> Quality {
        let mut q = Quality::GOOD;
        for (bit, flag) in [
            (0x80, Quality::IV),
            (0x40, Quality::NT),
            (0x20, Quality::SB),
            (0x10, Quality::BL),
            (0x01, Quality::OV),
        ] {
            if o & bit != 0 {
                q = q.with(flag);
            }
        }
        q
    }

    /// The IV/NT/SB/BL bits (and OV with `ov`) for SIQ, DIQ and QDS.
    fn qds(self, ov: bool) -> u8 {
        let mut o = 0;
        for (bit, flag) in [
            (0x80, Quality::IV),
            (0x40, Quality::NT),
            (0x20, Quality::SB),
            (0x10, Quality::BL),
        ] {
            if self.contains(flag) {
                o |= bit;
            }
        }
        if ov && self.contains(Quality::OV) {
            o |= 0x01;
        }
        o
    }

    /// From the IV/CA/CY bits of BCR.
    fn from_bcr(o: u8) -> Quality {
        let mut q = Quality::GOOD;
        for (bit, flag) in [
            (0x80, Quality::IV),
            (0x40, Quality::CA),
            (0x20, Quality::CY),
        ] {
            if o & bit != 0 {
                q = q.with(flag);
            }
        }
        q
    }

    fn bcr(self) -> u8 {
        let mut o = 0;
        for (bit, flag) in [
            (0x80, Quality::IV),
            (0x40, Quality::CA),
            (0x20, Quality::CY),
        ] {
            if self.contains(flag) {
                o |= bit;
            }
        }
        o
    }
}

/// The double point states (DPI, DCS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Double {
    Indeterminate0,
    Off,
    On,
    Indeterminate3,
}

impl Double {
    pub const ALL: [Double; 4] = [
        Double::Indeterminate0,
        Double::Off,
        Double::On,
        Double::Indeterminate3,
    ];

    pub fn from_bits(b: u8) -> Double {
        match b & 0x03 {
            0 => Double::Indeterminate0,
            1 => Double::Off,
            2 => Double::On,
            _ => Double::Indeterminate3,
        }
    }

    pub fn bits(self) -> u8 {
        match self {
            Double::Indeterminate0 => 0,
            Double::Off => 1,
            Double::On => 2,
            Double::Indeterminate3 => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Double::Indeterminate0 => "indeterminate_0",
            Double::Off => "off",
            Double::On => "on",
            Double::Indeterminate3 => "indeterminate_3",
        }
    }
}

/// The element of one information object.
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Single {
        on: bool,
        q: Quality,
    },
    Double {
        state: Double,
        q: Quality,
    },
    /// VTI: −64…63, and the transient flag.
    Step {
        value: i8,
        transient: bool,
        q: Quality,
    },
    Bits {
        bits: u32,
        q: Quality,
    },
    /// NVA: −1…1 − 2^−15 as its 16-bit raw value.
    Normalized {
        raw: i16,
        q: Quality,
    },
    Scaled {
        raw: i16,
        q: Quality,
    },
    Float {
        value: f32,
        q: Quality,
    },
    /// BCR: the counter and its sequence number.
    Total {
        count: i32,
        seq: u8,
        q: Quality,
    },
    /// COI of an end of initialisation.
    EndOfInit {
        coi: u8,
    },
    SingleCmd {
        on: bool,
        qu: u8,
        select: bool,
    },
    DoubleCmd {
        state: Double,
        qu: u8,
        select: bool,
    },
    /// RCS: `Double::Off` = lower, `Double::On` = higher.
    StepCmd {
        state: Double,
        qu: u8,
        select: bool,
    },
    SetNormalized {
        raw: i16,
        ql: u8,
        select: bool,
    },
    SetScaled {
        raw: i16,
        ql: u8,
        select: bool,
    },
    SetFloat {
        value: f32,
        ql: u8,
        select: bool,
    },
    BitsCmd {
        bits: u32,
    },
    /// QOI: 20 station, 21–36 groups.
    Interrogation {
        qoi: u8,
    },
    /// QCC: request (RQT) and freeze (FRZ) bits.
    CounterInterrogation {
        qcc: u8,
    },
    Read,
    /// The time is the object's time tag.
    ClockSync,
    ResetProcess {
        qrp: u8,
    },
    TestTime {
        tsc: u16,
    },
}

/// One information object.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub ioa: u32,
    pub element: Element,
    /// The time tag of a type that has one: CP56Time2a, or the minutes and
    /// milliseconds of a CP24Time2a with the rest left at zero.
    pub time: Option<Cp56>,
}

/// One ASDU.
#[derive(Debug, Clone, PartialEq)]
pub struct Asdu {
    pub ty: TypeId,
    pub cot: Cot,
    pub ca: u16,
    /// Objects with consecutive IOAs sent with SQ = 1.
    pub sequence: bool,
    pub objects: Vec<Object>,
}

/// The sizes of the data unit identifier and the IOA: fixed in IEC 104,
/// a system parameter of IEC 101.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// Octets of the cause of transmission: 1, or 2 with the originator.
    pub cot: u8,
    /// Octets of the common address: 1 (broadcast 255) or 2 (65535).
    pub ca: u8,
    /// Octets of the information object address: 1, 2 or 3.
    pub ioa: u8,
}

impl Sizes {
    /// COT 2, CA 2, IOA 3.
    pub const IEC104: Sizes = Sizes {
        cot: 2,
        ca: 2,
        ioa: 3,
    };

    /// The largest common address that is not broadcast.
    pub fn max_ca(self) -> u16 {
        if self.ca == 1 {
            254
        } else {
            65534
        }
    }

    /// The largest information object address.
    pub fn max_ioa(self) -> u32 {
        match self.ioa {
            1 => 0xFF,
            2 => 0xFFFF,
            _ => MAX_IOA,
        }
    }
}

/// Why octets are no ASDU this link reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AsduError {
    #[error("ASDU type {0} is not one this link reads")]
    UnknownType(u8),
    #[error("cause of transmission {0} is not one this link reads")]
    UnknownCause(u8),
    #[error("{0}: ASDU cut short")]
    Short(&'static str),
    #[error("{0}: {1} octets left over")]
    Trailing(&'static str, usize),
    #[error("{0}: no objects")]
    Empty(&'static str),
    #[error("{0}: more than 127 objects")]
    TooMany(&'static str),
    #[error("{0}: ASDU of {1} octets (at most 249)")]
    TooLong(&'static str, usize),
    #[error("{ty}: element {element} does not go in this type")]
    Mismatch {
        ty: &'static str,
        element: &'static str,
    },
    #[error("{0}: a sequence of objects whose addresses are not consecutive")]
    NotConsecutive(&'static str),
    #[error("{0}: information object address over 16777215")]
    Ioa(&'static str),
    #[error("{0}: information object address {1} does not fit in {2} octets")]
    IoaSize(&'static str, u32, u8),
    #[error("{0}: common address {1} does not fit in {2} octets")]
    CaSize(&'static str, u16, u8),
    #[error("{0}: {1}")]
    Time(&'static str, crate::time::TimeError),
}

/// The shape of a type's element and time tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Single,
    Double,
    Step,
    Bits,
    Normalized,
    NormalizedNoQ,
    Scaled,
    Float,
    Total,
    EndOfInit,
    SingleCmd,
    DoubleCmd,
    StepCmd,
    SetNormalized,
    SetScaled,
    SetFloat,
    BitsCmd,
    Interrogation,
    CounterInterrogation,
    Read,
    ClockSync,
    ResetProcess,
    TestTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tag {
    None,
    Cp24,
    Cp56,
}

impl TypeId {
    fn shape(self) -> (Shape, Tag) {
        use Shape as S;
        use TypeId as T;
        match self {
            T::MSpNa1 => (S::Single, Tag::None),
            T::MSpTa1 => (S::Single, Tag::Cp24),
            T::MSpTb1 => (S::Single, Tag::Cp56),
            T::MDpNa1 => (S::Double, Tag::None),
            T::MDpTa1 => (S::Double, Tag::Cp24),
            T::MDpTb1 => (S::Double, Tag::Cp56),
            T::MStNa1 => (S::Step, Tag::None),
            T::MStTa1 => (S::Step, Tag::Cp24),
            T::MStTb1 => (S::Step, Tag::Cp56),
            T::MBoNa1 => (S::Bits, Tag::None),
            T::MBoTa1 => (S::Bits, Tag::Cp24),
            T::MBoTb1 => (S::Bits, Tag::Cp56),
            T::MMeNa1 => (S::Normalized, Tag::None),
            T::MMeTa1 => (S::Normalized, Tag::Cp24),
            T::MMeTd1 => (S::Normalized, Tag::Cp56),
            T::MMeNd1 => (S::NormalizedNoQ, Tag::None),
            T::MMeNb1 => (S::Scaled, Tag::None),
            T::MMeTb1 => (S::Scaled, Tag::Cp24),
            T::MMeTe1 => (S::Scaled, Tag::Cp56),
            T::MMeNc1 => (S::Float, Tag::None),
            T::MMeTc1 => (S::Float, Tag::Cp24),
            T::MMeTf1 => (S::Float, Tag::Cp56),
            T::MItNa1 => (S::Total, Tag::None),
            T::MItTa1 => (S::Total, Tag::Cp24),
            T::MItTb1 => (S::Total, Tag::Cp56),
            T::MEiNa1 => (S::EndOfInit, Tag::None),
            T::CScNa1 => (S::SingleCmd, Tag::None),
            T::CScTa1 => (S::SingleCmd, Tag::Cp56),
            T::CDcNa1 => (S::DoubleCmd, Tag::None),
            T::CDcTa1 => (S::DoubleCmd, Tag::Cp56),
            T::CRcNa1 => (S::StepCmd, Tag::None),
            T::CRcTa1 => (S::StepCmd, Tag::Cp56),
            T::CSeNa1 => (S::SetNormalized, Tag::None),
            T::CSeTa1 => (S::SetNormalized, Tag::Cp56),
            T::CSeNb1 => (S::SetScaled, Tag::None),
            T::CSeTb1 => (S::SetScaled, Tag::Cp56),
            T::CSeNc1 => (S::SetFloat, Tag::None),
            T::CSeTc1 => (S::SetFloat, Tag::Cp56),
            T::CBoNa1 => (S::BitsCmd, Tag::None),
            T::CBoTa1 => (S::BitsCmd, Tag::Cp56),
            T::CIcNa1 => (S::Interrogation, Tag::None),
            T::CCiNa1 => (S::CounterInterrogation, Tag::None),
            T::CRdNa1 => (S::Read, Tag::None),
            T::CCsNa1 => (S::ClockSync, Tag::Cp56),
            T::CRpNa1 => (S::ResetProcess, Tag::None),
            T::CTsTa1 => (S::TestTime, Tag::Cp56),
        }
    }

    /// A type in monitor direction that carries a process value.
    pub fn monitor(self) -> bool {
        self.code() < 45
    }

    /// The time-tagged (CP56) form of a command type.
    pub fn with_time(self) -> TypeId {
        match self {
            TypeId::CScNa1 => TypeId::CScTa1,
            TypeId::CDcNa1 => TypeId::CDcTa1,
            TypeId::CRcNa1 => TypeId::CRcTa1,
            TypeId::CSeNa1 => TypeId::CSeTa1,
            TypeId::CSeNb1 => TypeId::CSeTb1,
            TypeId::CSeNc1 => TypeId::CSeTc1,
            TypeId::CBoNa1 => TypeId::CBoTa1,
            other => other,
        }
    }

    /// The command type without its time tag.
    pub fn without_time(self) -> TypeId {
        match self {
            TypeId::CScTa1 => TypeId::CScNa1,
            TypeId::CDcTa1 => TypeId::CDcNa1,
            TypeId::CRcTa1 => TypeId::CRcNa1,
            TypeId::CSeTa1 => TypeId::CSeNa1,
            TypeId::CSeTb1 => TypeId::CSeNb1,
            TypeId::CSeTc1 => TypeId::CSeNc1,
            TypeId::CBoTa1 => TypeId::CBoNa1,
            other => other,
        }
    }
}

impl Element {
    fn shape(&self) -> Shape {
        match self {
            Element::Single { .. } => Shape::Single,
            Element::Double { .. } => Shape::Double,
            Element::Step { .. } => Shape::Step,
            Element::Bits { .. } => Shape::Bits,
            Element::Normalized { .. } => Shape::Normalized,
            Element::Scaled { .. } => Shape::Scaled,
            Element::Float { .. } => Shape::Float,
            Element::Total { .. } => Shape::Total,
            Element::EndOfInit { .. } => Shape::EndOfInit,
            Element::SingleCmd { .. } => Shape::SingleCmd,
            Element::DoubleCmd { .. } => Shape::DoubleCmd,
            Element::StepCmd { .. } => Shape::StepCmd,
            Element::SetNormalized { .. } => Shape::SetNormalized,
            Element::SetScaled { .. } => Shape::SetScaled,
            Element::SetFloat { .. } => Shape::SetFloat,
            Element::BitsCmd { .. } => Shape::BitsCmd,
            Element::Interrogation { .. } => Shape::Interrogation,
            Element::CounterInterrogation { .. } => Shape::CounterInterrogation,
            Element::Read => Shape::Read,
            Element::ClockSync => Shape::ClockSync,
            Element::ResetProcess { .. } => Shape::ResetProcess,
            Element::TestTime { .. } => Shape::TestTime,
        }
    }

    /// For two command elements: the same select bit and value (the
    /// qualifier aside). `true` for any other pair: there is nothing that
    /// tells two of those apart.
    pub fn same_command(&self, other: &Element) -> bool {
        use Element as E;
        match (self, other) {
            (
                E::SingleCmd { on, select, .. },
                E::SingleCmd {
                    on: o, select: s, ..
                },
            ) => (on, select) == (o, s),
            (
                E::DoubleCmd { state, select, .. },
                E::DoubleCmd {
                    state: o,
                    select: s,
                    ..
                },
            )
            | (
                E::StepCmd { state, select, .. },
                E::StepCmd {
                    state: o,
                    select: s,
                    ..
                },
            ) => (state, select) == (o, s),
            (
                E::SetNormalized { raw, select, .. },
                E::SetNormalized {
                    raw: o, select: s, ..
                },
            )
            | (
                E::SetScaled { raw, select, .. },
                E::SetScaled {
                    raw: o, select: s, ..
                },
            ) => (raw, select) == (o, s),
            (
                E::SetFloat { value, select, .. },
                E::SetFloat {
                    value: o,
                    select: s,
                    ..
                },
            ) => (value, select) == (o, s),
            (E::BitsCmd { bits }, E::BitsCmd { bits: o }) => bits == o,
            _ => true,
        }
    }

    fn kind(&self) -> &'static str {
        match self.shape() {
            Shape::Single => "single point",
            Shape::Double => "double point",
            Shape::Step => "step position",
            Shape::Bits => "bitstring",
            Shape::Normalized | Shape::NormalizedNoQ => "normalized value",
            Shape::Scaled => "scaled value",
            Shape::Float => "float value",
            Shape::Total => "integrated total",
            Shape::EndOfInit => "end of initialisation",
            Shape::SingleCmd => "single command",
            Shape::DoubleCmd => "double command",
            Shape::StepCmd => "regulating step command",
            Shape::SetNormalized => "normalized set point",
            Shape::SetScaled => "scaled set point",
            Shape::SetFloat => "float set point",
            Shape::BitsCmd => "bitstring command",
            Shape::Interrogation => "interrogation",
            Shape::CounterInterrogation => "counter interrogation",
            Shape::Read => "read",
            Shape::ClockSync => "clock synchronisation",
            Shape::ResetProcess => "reset process",
            Shape::TestTime => "test",
        }
    }

    fn fits(&self, s: Shape) -> bool {
        self.shape() == s || (s == Shape::NormalizedNoQ && self.shape() == Shape::Normalized)
    }
}

/// QU and S/E of a command octet.
fn command_octet(low: u8, qu: u8, select: bool) -> u8 {
    low | ((qu & 0x1F) << 2) | if select { 0x80 } else { 0 }
}

struct Reader<'a> {
    rest: &'a [u8],
    ty: &'static str,
    ioa_size: u8,
}

impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], AsduError> {
        let (head, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or(AsduError::Short(self.ty))?;
        self.rest = rest;
        Ok(*head)
    }

    fn u8(&mut self) -> Result<u8, AsduError> {
        let [b] = self.take::<1>()?;
        Ok(b)
    }

    fn ioa(&mut self) -> Result<u32, AsduError> {
        Ok(match self.ioa_size {
            1 => u32::from(self.u8()?),
            2 => u32::from(u16::from_le_bytes(self.take::<2>()?)),
            _ => {
                let [a, b, c] = self.take::<3>()?;
                u32::from_le_bytes([a, b, c, 0])
            }
        })
    }

    fn element(&mut self, s: Shape) -> Result<Element, AsduError> {
        Ok(match s {
            Shape::Single => {
                let o = self.u8()?;
                Element::Single {
                    on: o & 0x01 != 0,
                    q: Quality::from_qds(o & 0xF0),
                }
            }
            Shape::Double => {
                let o = self.u8()?;
                Element::Double {
                    state: Double::from_bits(o),
                    q: Quality::from_qds(o & 0xF0),
                }
            }
            Shape::Step => {
                let [vti, qds] = self.take::<2>()?;
                // seven bits, two's complement
                let v = i8::from_le_bytes([(vti & 0x7F) << 1]) >> 1;
                Element::Step {
                    value: v,
                    transient: vti & 0x80 != 0,
                    q: Quality::from_qds(qds),
                }
            }
            Shape::Bits => {
                let bits = u32::from_le_bytes(self.take::<4>()?);
                Element::Bits {
                    bits,
                    q: Quality::from_qds(self.u8()?),
                }
            }
            Shape::Normalized => {
                let raw = i16::from_le_bytes(self.take::<2>()?);
                Element::Normalized {
                    raw,
                    q: Quality::from_qds(self.u8()?),
                }
            }
            Shape::NormalizedNoQ => Element::Normalized {
                raw: i16::from_le_bytes(self.take::<2>()?),
                q: Quality::GOOD,
            },
            Shape::Scaled => {
                let raw = i16::from_le_bytes(self.take::<2>()?);
                Element::Scaled {
                    raw,
                    q: Quality::from_qds(self.u8()?),
                }
            }
            Shape::Float => {
                let value = f32::from_le_bytes(self.take::<4>()?);
                Element::Float {
                    value,
                    q: Quality::from_qds(self.u8()?),
                }
            }
            Shape::Total => {
                let count = i32::from_le_bytes(self.take::<4>()?);
                let o = self.u8()?;
                Element::Total {
                    count,
                    seq: o & 0x1F,
                    q: Quality::from_bcr(o),
                }
            }
            Shape::EndOfInit => Element::EndOfInit { coi: self.u8()? },
            Shape::SingleCmd => {
                let o = self.u8()?;
                Element::SingleCmd {
                    on: o & 0x01 != 0,
                    qu: (o >> 2) & 0x1F,
                    select: o & 0x80 != 0,
                }
            }
            Shape::DoubleCmd | Shape::StepCmd => {
                let o = self.u8()?;
                let (state, qu, select) = (Double::from_bits(o), (o >> 2) & 0x1F, o & 0x80 != 0);
                if s == Shape::DoubleCmd {
                    Element::DoubleCmd { state, qu, select }
                } else {
                    Element::StepCmd { state, qu, select }
                }
            }
            Shape::SetNormalized | Shape::SetScaled => {
                let raw = i16::from_le_bytes(self.take::<2>()?);
                let qos = self.u8()?;
                let (ql, select) = (qos & 0x7F, qos & 0x80 != 0);
                if s == Shape::SetNormalized {
                    Element::SetNormalized { raw, ql, select }
                } else {
                    Element::SetScaled { raw, ql, select }
                }
            }
            Shape::SetFloat => {
                let value = f32::from_le_bytes(self.take::<4>()?);
                let qos = self.u8()?;
                Element::SetFloat {
                    value,
                    ql: qos & 0x7F,
                    select: qos & 0x80 != 0,
                }
            }
            Shape::BitsCmd => Element::BitsCmd {
                bits: u32::from_le_bytes(self.take::<4>()?),
            },
            Shape::Interrogation => Element::Interrogation { qoi: self.u8()? },
            Shape::CounterInterrogation => Element::CounterInterrogation { qcc: self.u8()? },
            Shape::Read => Element::Read,
            Shape::ClockSync => Element::ClockSync,
            Shape::ResetProcess => Element::ResetProcess { qrp: self.u8()? },
            Shape::TestTime => Element::TestTime {
                tsc: u16::from_le_bytes(self.take::<2>()?),
            },
        })
    }

    fn time(&mut self, tag: Tag) -> Result<Option<Cp56>, AsduError> {
        match tag {
            Tag::None => Ok(None),
            Tag::Cp24 => Ok(Some(Cp56::from_cp24(self.take::<3>()?))),
            Tag::Cp56 => Cp56::decode(self.take::<7>()?)
                .map(Some)
                .map_err(|e| AsduError::Time(self.ty, e)),
        }
    }
}

fn write_element(out: &mut Vec<u8>, e: &Element) {
    match *e {
        Element::Single { on, q } => out.push(u8::from(on) | q.qds(false)),
        Element::Double { state, q } => out.push(state.bits() | q.qds(false)),
        Element::Step {
            value,
            transient,
            q,
        } => {
            let [v] = value.to_le_bytes();
            out.push((v & 0x7F) | if transient { 0x80 } else { 0 });
            out.push(q.qds(true));
        }
        Element::Bits { bits, q } => {
            out.extend_from_slice(&bits.to_le_bytes());
            out.push(q.qds(true));
        }
        Element::Normalized { raw, q } | Element::Scaled { raw, q } => {
            out.extend_from_slice(&raw.to_le_bytes());
            out.push(q.qds(true));
        }
        Element::Float { value, q } => {
            out.extend_from_slice(&value.to_le_bytes());
            out.push(q.qds(true));
        }
        Element::Total { count, seq, q } => {
            out.extend_from_slice(&count.to_le_bytes());
            out.push((seq & 0x1F) | q.bcr());
        }
        Element::EndOfInit { coi } => out.push(coi),
        Element::SingleCmd { on, qu, select } => out.push(command_octet(u8::from(on), qu, select)),
        Element::DoubleCmd { state, qu, select } | Element::StepCmd { state, qu, select } => {
            out.push(command_octet(state.bits(), qu, select));
        }
        Element::SetNormalized { raw, ql, select } | Element::SetScaled { raw, ql, select } => {
            out.extend_from_slice(&raw.to_le_bytes());
            out.push((ql & 0x7F) | if select { 0x80 } else { 0 });
        }
        Element::SetFloat { value, ql, select } => {
            out.extend_from_slice(&value.to_le_bytes());
            out.push((ql & 0x7F) | if select { 0x80 } else { 0 });
        }
        Element::BitsCmd { bits } => out.extend_from_slice(&bits.to_le_bytes()),
        Element::Interrogation { qoi } => out.push(qoi),
        Element::CounterInterrogation { qcc } => out.push(qcc),
        Element::Read | Element::ClockSync => {}
        Element::ResetProcess { qrp } => out.push(qrp),
        Element::TestTime { tsc } => out.extend_from_slice(&tsc.to_le_bytes()),
    }
}

/// The largest information object address (three octets).
pub const MAX_IOA: u32 = 0xFF_FFFF;

impl Asdu {
    /// One object of type `ty` to station `ca`.
    pub fn single(ty: TypeId, cot: Cot, ca: u16, object: Object) -> Asdu {
        Asdu {
            ty,
            cot,
            ca,
            sequence: false,
            objects: vec![object],
        }
    }

    /// An ASDU of IEC 104 (COT 2, CA 2, IOA 3).
    pub fn decode(bytes: &[u8]) -> Result<Asdu, AsduError> {
        Asdu::decode_with(bytes, Sizes::IEC104)
    }

    /// An ASDU with the sizes of `z`. A one-octet common address 255 is
    /// read as the broadcast 65535.
    pub fn decode_with(bytes: &[u8], z: Sizes) -> Result<Asdu, AsduError> {
        let &[ty, vsq, cot, ref rest @ ..] = bytes else {
            return Err(AsduError::Short("ASDU"));
        };
        let (originator, rest) = if z.cot == 2 {
            let (&o, rest) = rest.split_first().ok_or(AsduError::Short("ASDU"))?;
            (o, rest)
        } else {
            (0, rest)
        };
        let (ca, body) = if z.ca == 1 {
            let (&c, rest) = rest.split_first().ok_or(AsduError::Short("ASDU"))?;
            (if c == 0xFF { 0xFFFF } else { u16::from(c) }, rest)
        } else {
            let (c, rest) = rest
                .split_first_chunk::<2>()
                .ok_or(AsduError::Short("ASDU"))?;
            (u16::from_le_bytes(*c), rest)
        };
        let ty = TypeId::try_from(ty).map_err(|_e| AsduError::UnknownType(ty))?;
        let name = ty.name();
        let cause = cot & 0x3F;
        let cot = Cot {
            cause: Cause::try_from(cause).map_err(|_e| AsduError::UnknownCause(cause))?,
            negative: cot & 0x40 != 0,
            test: cot & 0x80 != 0,
            originator,
        };
        let sequence = vsq & 0x80 != 0;
        let count = vsq & 0x7F;
        let (shape, tag) = ty.shape();
        let mut r = Reader {
            rest: body,
            ty: name,
            ioa_size: z.ioa,
        };
        let mut objects = Vec::with_capacity(usize::from(count));
        // a negative confirmation may come with no objects at all
        if count == 0 && !cot.negative {
            return Err(AsduError::Empty(name));
        }
        let mut ioa = 0;
        for n in 0..count {
            if !sequence || n == 0 {
                ioa = r.ioa()?;
            } else {
                ioa += 1;
                if ioa > z.max_ioa() {
                    return Err(AsduError::Ioa(name));
                }
            }
            let element = r.element(shape)?;
            let time = r.time(tag)?;
            objects.push(Object { ioa, element, time });
        }
        if !r.rest.is_empty() {
            return Err(AsduError::Trailing(name, r.rest.len()));
        }
        Ok(Asdu {
            ty,
            cot,
            ca,
            sequence,
            objects,
        })
    }

    /// The ASDU's octets (IEC 104 sizes), appended to `out`.
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), AsduError> {
        self.encode_with(out, Sizes::IEC104)
    }

    /// The ASDU's octets with the sizes of `z`, appended to `out`.
    pub fn encode_with(&self, out: &mut Vec<u8>, z: Sizes) -> Result<(), AsduError> {
        let name = self.ty.name();
        let count = u8::try_from(self.objects.len())
            .ok()
            .filter(|n| *n <= 127)
            .ok_or(AsduError::TooMany(name))?;
        let (shape, tag) = self.ty.shape();
        let start = out.len();
        out.push(self.ty.code());
        out.push(count | if self.sequence { 0x80 } else { 0 });
        out.push(
            self.cot.cause.code()
                | if self.cot.negative { 0x40 } else { 0 }
                | if self.cot.test { 0x80 } else { 0 },
        );
        if z.cot == 2 {
            out.push(self.cot.originator);
        }
        if z.ca == 1 {
            let ca = match self.ca {
                0xFFFF => 0xFF,
                ca => u8::try_from(ca)
                    .ok()
                    .filter(|c| *c != 0xFF)
                    .ok_or(AsduError::CaSize(name, ca, 1))?,
            };
            out.push(ca);
        } else {
            out.extend_from_slice(&self.ca.to_le_bytes());
        }
        let ioa_len = usize::from(z.ioa.clamp(1, 3));
        for (n, o) in self.objects.iter().enumerate() {
            if o.ioa > MAX_IOA {
                return Err(AsduError::Ioa(name));
            }
            if o.ioa > z.max_ioa() {
                return Err(AsduError::IoaSize(name, o.ioa, z.ioa));
            }
            if !o.element.fits(shape) {
                return Err(AsduError::Mismatch {
                    ty: name,
                    element: o.element.kind(),
                });
            }
            let first = self.objects.first().map_or(0, |f| f.ioa);
            if !self.sequence || n == 0 {
                out.extend_from_slice(o.ioa.to_le_bytes().get(..ioa_len).unwrap_or_default());
            } else if u32::try_from(n).ok().and_then(|n| first.checked_add(n)) != Some(o.ioa) {
                return Err(AsduError::NotConsecutive(name));
            }
            if shape == Shape::NormalizedNoQ {
                if let Element::Normalized { raw, .. } = o.element {
                    out.extend_from_slice(&raw.to_le_bytes());
                }
            } else {
                write_element(out, &o.element);
            }
            match tag {
                Tag::None => {}
                Tag::Cp24 => out.extend_from_slice(&o.time.unwrap_or_default().cp24()),
                Tag::Cp56 => out.extend_from_slice(&o.time.unwrap_or_default().encode()),
            }
        }
        let len = out.len() - start;
        if len > crate::apci::MAX_ASDU {
            return Err(AsduError::TooLong(name, len));
        }
        Ok(())
    }

    /// The ASDU's octets with the sizes of `z`.
    pub fn encode_sized(&self, z: Sizes) -> Result<Vec<u8>, AsduError> {
        let mut out = Vec::with_capacity(16);
        self.encode_with(&mut out, z)?;
        Ok(out)
    }

    pub fn encode(&self) -> Result<Vec<u8>, AsduError> {
        let mut out = Vec::with_capacity(16);
        self.encode_into(&mut out)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(a: &Asdu) -> Vec<u8> {
        let bytes = a.encode().unwrap();
        assert_eq!(&Asdu::decode(&bytes).unwrap(), a);
        bytes
    }

    #[test]
    fn iec101_sizes() {
        // COT 1, CA 1, IOA 2: the IEC 101 defaults of most stations
        let z = Sizes {
            cot: 1,
            ca: 1,
            ioa: 2,
        };
        let gi = Asdu::single(
            TypeId::CIcNa1,
            Cot::new(Cause::Activation, 0),
            3,
            Object {
                ioa: 0,
                element: Element::Interrogation { qoi: 20 },
                time: None,
            },
        );
        let bytes = gi.encode_sized(z).unwrap();
        assert_eq!(bytes, [0x64, 0x01, 0x06, 0x03, 0x00, 0x00, 0x14]);
        assert_eq!(Asdu::decode_with(&bytes, z).unwrap(), gi);
        let mut m = Asdu::single(
            TypeId::MMeNb1,
            Cot::new(Cause::Spontaneous, 0),
            0xFFFF,
            Object {
                ioa: 0x1234,
                element: Element::Scaled {
                    raw: -2,
                    q: Quality::GOOD,
                },
                time: None,
            },
        );
        let bytes = m.encode_sized(z).unwrap();
        assert_eq!(bytes, [11, 1, 3, 0xFF, 0x34, 0x12, 0xFE, 0xFF, 0x00]);
        assert_eq!(Asdu::decode_with(&bytes, z).unwrap(), m);
        // COT 2 with an originator, CA 2, IOA 1
        let z2 = Sizes {
            cot: 2,
            ca: 2,
            ioa: 1,
        };
        m.cot.originator = 9;
        m.ca = 300;
        m.objects[0].ioa = 0x12;
        let bytes = m.encode_sized(z2).unwrap();
        assert_eq!(bytes, [11, 1, 3, 9, 0x2C, 0x01, 0x12, 0xFE, 0xFF, 0x00]);
        assert_eq!(Asdu::decode_with(&bytes, z2).unwrap(), m);
        // what does not fit is refused
        assert!(m.encode_sized(z).is_err(), "CA 300 in one octet");
        m.ca = 1;
        m.objects[0].ioa = 0x1_0000;
        assert!(m.encode_sized(z).is_err(), "IOA in two octets");
    }

    #[test]
    fn general_interrogation() {
        let gi = Asdu::single(
            TypeId::CIcNa1,
            Cot::new(Cause::Activation, 0),
            1,
            Object {
                ioa: 0,
                element: Element::Interrogation { qoi: 20 },
                time: None,
            },
        );
        // the octets every IEC 104 trace shows for a station interrogation
        assert_eq!(
            roundtrip(&gi),
            [0x64, 0x01, 0x06, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x14]
        );
    }

    #[test]
    fn measured_values() {
        // M_ME_NC_1, two objects, spontaneous, CA 7: 1.5 at 4201 (OV), −2 at 4205
        let a = Asdu {
            ty: TypeId::MMeNc1,
            cot: Cot::new(Cause::Spontaneous, 0),
            ca: 7,
            sequence: false,
            objects: vec![
                Object {
                    ioa: 4201,
                    element: Element::Float {
                        value: 1.5,
                        q: Quality::OV,
                    },
                    time: None,
                },
                Object {
                    ioa: 4205,
                    element: Element::Float {
                        value: -2.0,
                        q: Quality::GOOD,
                    },
                    time: None,
                },
            ],
        };
        let bytes = roundtrip(&a);
        assert_eq!(
            bytes,
            [
                0x0D, 0x02, 0x03, 0x00, 0x07, 0x00, //
                0x69, 0x10, 0x00, 0x00, 0x00, 0xC0, 0x3F, 0x01, //
                0x6D, 0x10, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00,
            ]
        );
    }

    #[test]
    fn sequence_of_single_points() {
        let a = Asdu {
            ty: TypeId::MSpNa1,
            cot: Cot::new(Cause::Interrogated, 0),
            ca: 1,
            sequence: true,
            objects: (0..3)
                .map(|i| Object {
                    ioa: 1001 + i,
                    element: Element::Single {
                        on: i == 1,
                        q: if i == 2 { Quality::IV } else { Quality::GOOD },
                    },
                    time: None,
                })
                .collect(),
        };
        let bytes = roundtrip(&a);
        assert_eq!(
            bytes,
            [0x01, 0x83, 0x14, 0x00, 0x01, 0x00, 0xE9, 0x03, 0x00, 0x00, 0x01, 0x80]
        );
    }

    #[test]
    fn step_totals_and_normalized() {
        for (element, ty) in [
            (
                Element::Step {
                    value: -64,
                    transient: true,
                    q: Quality::NT,
                },
                TypeId::MStNa1,
            ),
            (
                Element::Total {
                    count: -5,
                    seq: 31,
                    q: Quality::CY.with(Quality::IV),
                },
                TypeId::MItNa1,
            ),
            (
                Element::Normalized {
                    raw: -32768,
                    q: Quality::GOOD,
                },
                TypeId::MMeNd1,
            ),
            (
                Element::Double {
                    state: Double::On,
                    q: Quality::SB,
                },
                TypeId::MDpNa1,
            ),
            (
                Element::Bits {
                    bits: 0xDEAD_BEEF,
                    q: Quality::BL,
                },
                TypeId::MBoNa1,
            ),
        ] {
            roundtrip(&Asdu::single(
                ty,
                Cot::new(Cause::Spontaneous, 3),
                65534,
                Object {
                    ioa: MAX_IOA,
                    element,
                    time: None,
                },
            ));
        }
    }

    #[test]
    fn commands() {
        let c = Asdu::single(
            TypeId::CScNa1,
            Cot::new(Cause::Activation, 0),
            1,
            Object {
                ioa: 6001,
                element: Element::SingleCmd {
                    on: true,
                    qu: 1,
                    select: true,
                },
                time: None,
            },
        );
        assert_eq!(
            roundtrip(&c),
            [0x2D, 0x01, 0x06, 0x00, 0x01, 0x00, 0x71, 0x17, 0x00, 0x85]
        );
        let t = Cp56::from_unix_ms(1_765_000_000_123).unwrap();
        roundtrip(&Asdu::single(
            TypeId::CSeTc1,
            Cot::new(Cause::Activation, 0),
            1,
            Object {
                ioa: 7001,
                element: Element::SetFloat {
                    value: 49.95,
                    ql: 0,
                    select: false,
                },
                time: Some(t),
            },
        ));
        roundtrip(&Asdu::single(
            TypeId::CCsNa1,
            Cot::new(Cause::Activation, 0),
            1,
            Object {
                ioa: 0,
                element: Element::ClockSync,
                time: Some(t),
            },
        ));
    }

    #[test]
    fn negative_confirmation_without_objects() {
        let a = Asdu::decode(&[0x2D, 0x00, 0x47, 0x00, 0x01, 0x00]).unwrap();
        assert!(a.cot.negative);
        assert_eq!(a.cot.cause, Cause::ActivationCon);
        assert!(a.objects.is_empty());
    }

    #[test]
    fn refused_octets() {
        assert_eq!(
            Asdu::decode(&[0x7F, 0x01, 0x03, 0x00, 0x01, 0x00]),
            Err(AsduError::UnknownType(0x7F))
        );
        assert_eq!(
            Asdu::decode(&[0x0D, 0x01, 0x03, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00]),
            Err(AsduError::Short("M_ME_NC_1"))
        );
        assert_eq!(
            Asdu::decode(&[0x01, 0x01, 0x03, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00]),
            Err(AsduError::Trailing("M_SP_NA_1", 1))
        );
        assert_eq!(
            Asdu::decode(&[0x01, 0x00, 0x03, 0x00, 0x01, 0x00]),
            Err(AsduError::Empty("M_SP_NA_1"))
        );
        let wrong = Asdu::single(
            TypeId::MSpNa1,
            Cot::new(Cause::Spontaneous, 0),
            1,
            Object {
                ioa: 1,
                element: Element::Read,
                time: None,
            },
        );
        assert!(matches!(wrong.encode(), Err(AsduError::Mismatch { .. })));
    }
}
