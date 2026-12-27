; Hello: some letters as big as they like to be, a ball that bounces, and a
; tune. It's a good one to look around in, and to change.

        .title "Hello"

UPRIGHT = 0
        .include "lib/start.inc"

Wave    = FREE                  ; where they've got to
Line    = FREE+1
Which   = FREE+2
Fall    = FREE+3                ; how fast the ball's going, up or down
Height  = FREE+5
BallAt  = FREE+7
BallBy  = FREE+8

FLOOR   = 88

Main:   lda #<Colours
        ldy #>Colours
        jsr Colours_
        song Tune
        lda #20
        sta BallAt
        lda #1
        sta BallBy
        lda #<Sky_              ; the sky's one pen, in a new colour for each line
        sta Raster
        lda #>Sky_
        sta Raster+1
        lda TIM0CTLA
        ora #$80
        sta TIM0CTLA

Loop:   lda #0
        jsr Clear
        jsr Letters
        jsr Bounce
        print 23, 4, 15, Says
        jsr Flip
        inc Wave
        inc Wave
        bra Loop
Says:   .text "From a Lynx, to you", 0

; Five sprites, each a little further round the wave than the last
Letters:
        ldx #0
        ldy #0
.next:  sty Which
        txa                     ; an eighth of the way round
        lsr
        clc
        adc Wave
        tay
        lda Sizes,y             ; how big, in sixteenths
        sta MATHD
        lda #16
        sta MATHB
        stz MATHA
.sum:   bit SPRSYS
        bmi .sum
        lda MATHH
        sta List+11,x
        sta List+13,x
        lda MATHG
        sta List+12,x
        sta List+14,x
        lda Highs,y
        sta List+9,x
        txa
        clc
        adc #23
        tax
        ldy Which
        iny
        cpy #5
        bne .next
        draw List
        rts

; The ball falls faster and faster, and comes back up as fast as it hit the floor.
Bounce: clc
        lda Fall
        adc #18
        sta Fall
        lda Fall+1
        adc #0
        sta Fall+1
        clc
        lda Height
        adc Fall
        sta Height
        lda Height+1
        adc Fall+1
        sta Height+1
        cmp #FLOOR-12
        bcc .up
        bit Fall+1
        bmi .up
        lda #FLOOR-12
        sta Height+1
        lda #<-$2F0
        sta Fall
        lda #>-$2F0
        sta Fall+1
        noise Thud
.up:    clc
        lda BallAt
        adc BallBy
        sta BallAt
        cmp #14
        beq .turn
        cmp #146
        bne .draw
.turn:  sec
        lda #0
        sbc BallBy
        sta BallBy
.draw:  lda BallAt
        sta BallX
        sta ShadowX
        lda Height+1
        sta BallY
        lsr                     ; its shadow's bigger the nearer it is
        adc #$80
        sta ShadowWide
        stz ShadowWide+1
        draw ShadowSprite
        rts

; When each line starts
Sky_:   phx
        lda TIM2CNT             ; how many there are to go: 101 as the first starts
        eor #$FF
        sec
        adc #101
        cmp #102
        bcs .off
        tax
        lda SkyGreen,x
        sta GREEN0
        lda SkyRest,x
        sta BLUERED0
.off:   plx
        pla
        rti

Sizes:  .sine 256, 7, 20
Highs:  .sine 256, 14, 44

; The letters: 4 bits a dot, sprites that see-through dots leave alone, in full with their sizes and pens
List:

        .byte $C5, $10, $20
        .word *+20, LetterH, 20, 44, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
        .byte $C5, $10, $20
        .word *+20, LetterE, 50, 44, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
        .byte $C5, $10, $20
        .word *+20, LetterL, 80, 44, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
        .byte $C5, $10, $20
        .word *+20, LetterL, 110, 44, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
        .byte $C5, $10, $20
        .word 0, LetterO, 140, 44, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF

ShadowSprite:
        .byte $05, $10, $20
        .word BallSprite, Shadow
ShadowX: .word 0, FLOOR+4
ShadowWide: .word $100, $100
        .byte $09, 0, 0, 0, 0, 0, 0, 0
BallSprite:
        .byte $C5, $10, $20
        .word 0, Ball
BallX:  .word 0
BallY:  .word 0, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF

Thud:   .byte $1C, $0C, 60, 1, 40, 6, 14

Tune:   .byte 8
        .word Melody, Chords, Bass, 0
Melody: .byte $38, $20, $07, 13, 5, 64
        .notes 1, 12, "E5 - G5 - A5 - - G5 | E5 - - - . - G5 - | A5 - C6 - B5 - G5 - | A5 - - - - - . -"
        .notes 1, 12, "E5 - G5 - A5 - - C6 | B5 - - G5 - - E5 - | G5 - F5 - E5 - G#4 - | A4 - - - - - . -"
Chords: .byte $39, $20, $07, 9, 3, 64
        .notes 2, 12, "A3 E4 C4 E4 A3 E4 C4 E4 | G3 E4 C4 E4 G3 E4 C4 E4 | F3 C4 A3 C4 G3 D4 B3 D4 | A3 E4 C4 E4 A3 E4 C4 E4"
        .notes 2, 12, "A3 E4 C4 E4 A3 E4 C4 E4 | G3 D4 B3 D4 E3 B3 G3 B3 | F3 C4 A3 C4 E3 B3 G#3 B3 | A3 E4 C4 E4 A3 E4 C4 E4"
Bass:   .byte $3B, $20, $07, 15, 4, 64
        .notes 8, 12, "A1 - - A1 - - A2 - | C2 - - C2 - - G1 - | F1 - - F1 G1 - - - | A1 - - A1 - - E1 -"
        .notes 8, 12, "A1 - - A1 - - A2 - | G1 - - G1 E1 - - - | F1 - - - E1 - - - | A1 - - A1 - - . -"

        .include "lib/hello.inc"
