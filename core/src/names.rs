//! What the hardware's registers are called, as Epyx's documents had them.

pub const REGISTERS: [(u16, &str); 156] = [
    (0xFC00, "TMPADRL"), (0xFC01, "TMPADRH"), (0xFC02, "TILTACUML"), (0xFC03, "TILTACUMH"), (0xFC04, "HOFFL"), (0xFC05, "HOFFH"), (0xFC06, "VOFFL"), (0xFC07, "VOFFH"),
    (0xFC08, "VIDBASL"), (0xFC09, "VIDBASH"), (0xFC0A, "COLLBASL"), (0xFC0B, "COLLBASH"), (0xFC0C, "VIDADRL"), (0xFC0D, "VIDADRH"), (0xFC0E, "COLLADRL"), (0xFC0F, "COLLADRH"),
    (0xFC10, "SCBNEXTL"), (0xFC11, "SCBNEXTH"), (0xFC12, "SPRDLINEL"), (0xFC13, "SPRDLINEH"), (0xFC14, "HPOSSTRTL"), (0xFC15, "HPOSSTRTH"), (0xFC16, "VPOSSTRTL"), (0xFC17, "VPOSSTRTH"),
    (0xFC18, "SPRHSIZL"), (0xFC19, "SPRHSIZH"), (0xFC1A, "SPRVSIZL"), (0xFC1B, "SPRVSIZH"), (0xFC1C, "STRETCHL"), (0xFC1D, "STRETCHH"), (0xFC1E, "TILTL"), (0xFC1F, "TILTH"),
    (0xFC20, "SPRDOFFL"), (0xFC21, "SPRDOFFH"), (0xFC22, "SPRVPOSL"), (0xFC23, "SPRVPOSH"), (0xFC24, "COLLOFFL"), (0xFC25, "COLLOFFH"), (0xFC26, "VSIZACUML"), (0xFC27, "VSIZACUMH"),
    (0xFC28, "HSIZOFFL"), (0xFC29, "HSIZOFFH"), (0xFC2A, "VSIZOFFL"), (0xFC2B, "VSIZOFFH"), (0xFC2C, "SCBADRL"), (0xFC2D, "SCBADRH"), (0xFC2E, "PROCADRL"), (0xFC2F, "PROCADRH"),
    (0xFC52, "MATHD"), (0xFC53, "MATHC"), (0xFC54, "MATHB"), (0xFC55, "MATHA"), (0xFC56, "MATHP"), (0xFC57, "MATHN"), (0xFC60, "MATHH"), (0xFC61, "MATHG"), (0xFC62, "MATHF"), (0xFC63, "MATHE"),
    (0xFC6C, "MATHM"), (0xFC6D, "MATHL"), (0xFC6E, "MATHK"), (0xFC6F, "MATHJ"),
    (0xFC80, "SPRCTL0"), (0xFC81, "SPRCTL1"), (0xFC82, "SPRCOLL"), (0xFC83, "SPRINIT"), (0xFC88, "SUZYHREV"), (0xFC89, "SUZYSREV"), (0xFC90, "SUZYBUSEN"), (0xFC91, "SPRGO"), (0xFC92, "SPRSYS"),
    (0xFCB0, "JOYSTICK"), (0xFCB1, "SWITCHES"), (0xFCB2, "RCART0"), (0xFCB3, "RCART1"),
    (0xFD00, "TIM0BKUP"), (0xFD01, "TIM0CTLA"), (0xFD02, "TIM0CNT"), (0xFD03, "TIM0CTLB"), (0xFD04, "TIM1BKUP"), (0xFD05, "TIM1CTLA"), (0xFD06, "TIM1CNT"), (0xFD07, "TIM1CTLB"),
    (0xFD08, "TIM2BKUP"), (0xFD09, "TIM2CTLA"), (0xFD0A, "TIM2CNT"), (0xFD0B, "TIM2CTLB"), (0xFD0C, "TIM3BKUP"), (0xFD0D, "TIM3CTLA"), (0xFD0E, "TIM3CNT"), (0xFD0F, "TIM3CTLB"),
    (0xFD10, "TIM4BKUP"), (0xFD11, "TIM4CTLA"), (0xFD12, "TIM4CNT"), (0xFD13, "TIM4CTLB"), (0xFD14, "TIM5BKUP"), (0xFD15, "TIM5CTLA"), (0xFD16, "TIM5CNT"), (0xFD17, "TIM5CTLB"),
    (0xFD18, "TIM6BKUP"), (0xFD19, "TIM6CTLA"), (0xFD1A, "TIM6CNT"), (0xFD1B, "TIM6CTLB"), (0xFD1C, "TIM7BKUP"), (0xFD1D, "TIM7CTLA"), (0xFD1E, "TIM7CNT"), (0xFD1F, "TIM7CTLB"),
    (0xFD20, "AUD0VOL"), (0xFD21, "AUD0SHFTFB"), (0xFD22, "AUD0OUTVAL"), (0xFD23, "AUD0L8SHFT"), (0xFD24, "AUD0TBACK"), (0xFD25, "AUD0CTL"), (0xFD26, "AUD0COUNT"), (0xFD27, "AUD0MISC"),
    (0xFD28, "AUD1VOL"), (0xFD29, "AUD1SHFTFB"), (0xFD2A, "AUD1OUTVAL"), (0xFD2B, "AUD1L8SHFT"), (0xFD2C, "AUD1TBACK"), (0xFD2D, "AUD1CTL"), (0xFD2E, "AUD1COUNT"), (0xFD2F, "AUD1MISC"),
    (0xFD30, "AUD2VOL"), (0xFD31, "AUD2SHFTFB"), (0xFD32, "AUD2OUTVAL"), (0xFD33, "AUD2L8SHFT"), (0xFD34, "AUD2TBACK"), (0xFD35, "AUD2CTL"), (0xFD36, "AUD2COUNT"), (0xFD37, "AUD2MISC"),
    (0xFD38, "AUD3VOL"), (0xFD39, "AUD3SHFTFB"), (0xFD3A, "AUD3OUTVAL"), (0xFD3B, "AUD3L8SHFT"), (0xFD3C, "AUD3TBACK"), (0xFD3D, "AUD3CTL"), (0xFD3E, "AUD3COUNT"), (0xFD3F, "AUD3MISC"),
    (0xFD40, "ATTENREG0"), (0xFD41, "ATTENREG1"), (0xFD42, "ATTENREG2"), (0xFD43, "ATTENREG3"), (0xFD44, "MPAN"), (0xFD50, "MSTEREO"),
    (0xFD80, "INTRST"), (0xFD81, "INTSET"), (0xFD84, "MAGRDY0"), (0xFD85, "MAGRDY1"), (0xFD86, "AUDIN"), (0xFD87, "SYSCTL1"), (0xFD88, "MIKEYHREV"), (0xFD89, "MIKEYSREV"),
    (0xFD8A, "IODIR"), (0xFD8B, "IODAT"), (0xFFF9, "MAPCTL"),
];
/// The rest of them; and other names that some go by.
const MORE: [(u16, &str); 45] = [
    (0xFD8C, "SERCTL"), (0xFD8D, "SERDAT"), (0xFD90, "SDONEACK"), (0xFD91, "CPUSLEEP"), (0xFD92, "DISPCTL"), (0xFD93, "PBKUP"), (0xFD94, "DISPADRL"), (0xFD95, "DISPADRH"),
    (0xFD9C, "MTEST0"), (0xFD9D, "MTEST1"), (0xFD9E, "MTEST2"),
    (0xFFFA, "NMI_VECTOR"), (0xFFFC, "RESET_VECTOR"), (0xFFFE, "IRQ_VECTOR"),
    // Words are known by their first bytes.
    (0xFC00, "TMPADR"), (0xFC02, "TILTACUM"), (0xFC04, "HOFF"), (0xFC06, "VOFF"), (0xFC08, "VIDBAS"), (0xFC0A, "COLLBAS"), (0xFC0C, "VIDADR"), (0xFC0E, "COLLADR"), (0xFC10, "SCBNEXT"), (0xFC12, "SPRDLINE"), (0xFC14, "HPOSSTRT"), (0xFC16, "VPOSSTRT"),
    (0xFC18, "SPRHSIZ"), (0xFC1A, "SPRVSIZ"), (0xFC1C, "STRETCH"), (0xFC1E, "TILT"), (0xFC20, "SPRDOFF"), (0xFC22, "SPRVPOS"), (0xFC24, "COLLOFF"), (0xFC26, "VSIZACUM"), (0xFC28, "HSIZOFF"), (0xFC2A, "VSIZOFF"), (0xFC2C, "SCBADR"), (0xFC2E, "PROCADR"),
    (0xFD94, "DISPADR"), (0xFD00, "HTIMBKUP"), (0xFD01, "HTIMCTLA"), (0xFD08, "VTIMBKUP"), (0xFD09, "VTIMCTLA"), (0xFDA0, "GCOLMAP"), (0xFDB0, "RBCOLMAP"),
];

fn colour(a: u32) -> Option<String> {
    match a { 0xFDA0..=0xFDAF => Some(format!("GREEN{:X}", a & 15)), 0xFDB0..=0xFDBF => Some(format!("BLUERED{:X}", a & 15)), _ => None }
}
/// A register's name, for somewhere it's at.
pub fn hardware(a: u32) -> Option<String> {
    if !(0xFC00..0x1_0000).contains(&a) {
        return None;
    }
    colour(a).or_else(|| REGISTERS.iter().chain(&MORE).find(|r| r.0 as u32 == a).map(|r| r.1.into()))
}
/// Where something with a name of its own is.
pub fn address(n: &str) -> Option<u32> {
    let own = REGISTERS.iter().chain(&MORE).find(|r| r.1.eq_ignore_ascii_case(n)).map(|r| r.0 as u32);
    own.or_else(|| (0xFDA0..0xFDC0).find(|a| colour(*a).unwrap().eq_ignore_ascii_case(n)))
}
pub fn all() -> impl Iterator<Item = (String, u32)> {
    REGISTERS.iter().chain(&MORE).map(|r| (r.1.to_string(), r.0 as u32)).chain((0xFDA0..0xFDC0).map(|a| (colour(a).unwrap(), a)))
}
