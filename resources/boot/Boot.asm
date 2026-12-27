; MacLynx's own boot ROM: 512 bytes at $FE00.
;
; It has none of Atari's code in it. It sets the console up as programs
; expect to find it, then asks the emulator to put whatever there is to run
; in memory. It can't undo the encryption that cartridges made for sale
; start with: that needs Atari's.

        *=$FE00

; Chooses a block of the cartridge, by the number in A. Programs call this
; one, so it has to be here. Everything but A is as it was.
select: phx
        phy
        ldy #8
.bit:   ldx #$00
        asl
        bcc .out
        ldx #$02
.out:   stx $FD8B
        ldx #$03                ; up, with the power on
        stx $FD87
        dex
        stx $FD87
        dey
        bne .bit
        stz $FD8B
        ply
        plx
        rts

        .align $180
start:  sei
        cld
        ldx #$FF
        txs
        stz $FFF9

        ldx #timing_end-timing-2
.next:  ldy timing,x
        lda timing+1,x
        sta $FD00,y
        dex
        dex
        bpl .next

        ldx #31                 ; black, but for the last
.dark:  stz $FDA0,x
        dex
        bpl .dark
        lda #$0E
        sta $FDAF
        lda #$3E
        sta $FDBF
        stz $FD94
        lda #$20
        sta $FD95

        lda #$FF
        sta $FDFE               ; there's nothing there: it's how it asks
.stay:  bra .stay

nothing: rti

; Last first.
timing: .byte $01,$18, $00,$9E, $09,$1F, $08,$68, $92,$0D, $93,$29, $8A,$03, $8B,$02, $87,$02

timing_end:

        .res $FFFA-*, $00
        .word nothing, start, start
