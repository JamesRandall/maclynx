; What's shown when there's nothing that our boot ROM can start: A is 1 if
; there's no cartridge, and 0 if it's one whose start is encrypted.
; (The letters are the ones the programs use.)

UPRIGHT = 0
text    = $10
x_      = $12
y_      = $13

        tay
        lda #1
        sta $FC90
        lda #$F3
        sta $FC83
        stz $FC04
        stz $FC06
        stz $FC08               ; it draws where the picture is
        lda #$20
        sta $FC09
        lda #$7F
        sta $FC28
        sta $FC2A
        stz $FDA0               ; a dark blue, and a pale one
        lda #$41
        sta $FDB0
        lda #$0D
        sta $FDAF
        lda #$FC
        sta $FDBF
        lda #$0A                ; and amber
        sta $FDAE
        lda #$2F
        sta $FDBE

        ldx #<empty
        lda #>empty
        cpy #1
        beq .which
        ldx #<locked
        lda #>locked
.which: stx text
        sta text+1

; Each line is where it goes, its pen, and its letters up to a 0. A 0 instead ends them all.
line:   jsr next
        beq stay
        sta x_
        jsr next
        sta y_
        jsr next
        sta pen
.letter: jsr next
        beq line
        sec
        sbc #' '
        sta $FC52
        lda #LETTERBYTES
        sta $FC54
        stz $FC55
.sum:   bit $FC92
        bmi .sum
        clc
        lda $FC60
        adc #<Font
        sta data
        lda $FC61
        adc #>Font
        sta data+1
        lda x_
        sta across
        clc
        adc #6
        sta x_
        lda y_
        sta down
        lda #<sprite
        sta $FC10
        lda #>sprite
        sta $FC11
        lda #1
        sta $FC91
        stz $FD90
        stz $FD91
        bra .letter
stay:   bra stay

next:   lda (text)
        inc text
        bne .same
        inc text+1
.same:  tax
        rts

sprite: .byte $05, $90, $20
        .word 0
data:   .word 0
across: .word 0
down:   .word 0, $100, $100
pen:    .byte 0, 0, 0, 0, 0, 0, 0, 0

locked: .byte 4, 8, 14
        .text "This cartridge needs a", 0
        .byte 4, 18, 14
        .text "Lynx's own boot ROM.", 0
        .byte 4, 36, 15
        .text "It starts with something", 0
        .byte 4, 46, 15
        .text "encrypted, which only the", 0
        .byte 4, 56, 15
        .text "console's ROM can read.", 0
        .byte 4, 74, 15
        .text "If you've copied yours,", 0
        .byte 4, 84, 15
        .text "add it in Settings.", 0
        .byte 0
empty:  .byte 16, 46, 14
        .text "There's no cartridge.", 0
        .byte 0

