; Where things are on a Lynx, by the names in Epyx's documents.

; Suzy, who draws sprites and does sums
HOFF      = $FC04               ; where the screen is over what's drawn
VOFF      = $FC06
VIDBAS    = $FC08               ; what sprites are drawn in
COLLBAS   = $FC0A
SCBNEXT   = $FC10               ; the first of a list of them
COLLOFF   = $FC24
HSIZOFF   = $FC28
VSIZOFF   = $FC2A
MATHD     = $FC52               ; AB x CD = EFGH, which starts when A's written
MATHC     = $FC53
MATHB     = $FC54
MATHA     = $FC55
MATHP     = $FC56               ; EFGH / NP = ABCD, which starts with E
MATHN     = $FC57
MATHH     = $FC60
MATHG     = $FC61
MATHF     = $FC62
MATHE     = $FC63
SPRINIT   = $FC83
SUZYBUSEN = $FC90
SPRGO     = $FC91
SPRSYS    = $FC92
JOYSTICK  = $FCB0
SWITCHES  = $FCB1
RCART0    = $FCB2

; Mikey: timers, sound and the picture
TIM0BKUP  = $FD00
TIM0CTLA  = $FD01
TIM2BKUP  = $FD08
TIM2CTLA  = $FD09
TIM2CNT   = $FD0A
AUD0VOL   = $FD20               ; and each of the four, 8 further on
AUD0FEED  = $FD21
AUD0OUT   = $FD22
AUD0SHIFT = $FD23
AUD0BKUP  = $FD24
AUD0CTLA  = $FD25
AUD0CNT   = $FD26
AUD0MISC  = $FD27
ATTENREG0 = $FD40
MPAN      = $FD44
MSTEREO   = $FD50
INTRST    = $FD80
INTSET    = $FD81
SYSCTL1   = $FD87
IODIR     = $FD8A
IODAT     = $FD8B
SDONEACK  = $FD90
CPUSLEEP  = $FD91
DISPCTL   = $FD92
DISPADR   = $FD94
GREEN0    = $FDA0
BLUERED0  = $FDB0
MAPCTL    = $FFF9
IRQVECTOR = $FFFE

; What the bits of JOYSTICK mean
UP_     = $80
DOWN_   = $40
LEFT_   = $20
RIGHT_  = $10
OPT1_   = $08
OPT2_   = $04
B_      = $02
A_      = $01
