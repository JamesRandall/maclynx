; Keeping things in a cartridge's memory, which is still there when it's been off: a 93C46, of 64 words.
; Two of the lines that say which byte of the cartridge is wanted go to it instead, and one pin of its own.

SaveAt   = MusicState+48
SaveWord = MusicState+50

; Reads the word at A into SaveWord.
LoadWord:
        and #$3F
        ora #$80
        jsr Command
        lda #$0B                ; let it have the pin
        sta IODIR
        ldy #16
.bit:   jsr Pulse
        lda IODAT
        and #$10
        cmp #$10
        rol SaveWord
        rol SaveWord+1
        dey
        bne .bit
        lda #$1B
        sta IODIR
        bra Finish

; Writes SaveWord to the word at A.
StoreWord:
        pha
        lda #$30                ; let it be written to
        jsr Command
        jsr Finish
        pla
        and #$3F
        ora #$40
        jsr Command
        lda SaveWord+1
        jsr Send
        lda SaveWord
        jsr Send
        jsr Finish
        lda Ticks               ; it needs a hundredth of a second to do it
        clc
        adc #2
.wait:  cmp Ticks
        bne .wait
        lda #$00                ; and don't let it be any more
        jsr Command

; The start of a block, where it isn't chosen
Finish: lda #3
        sta SYSCTL1
        lda #2
        sta SYSCTL1
        rts
; Chooses it, and sends a 1 and then the eight bits in A.
Command:
        pha
        jsr Finish
        lda #$1B
        sta IODIR
        ldx #128
.along: lda RCART0
        dex
        bne .along
        sec
        jsr SendBit
        pla
Send:   sta SaveAt
        ldy #8
.bit:   asl SaveAt
        jsr SendBit
        dey
        bne .bit
        rts
SendBit:
        lda #$02
        bcc .low
        lda #$12
.low:   sta IODAT
; Its clock goes down for two bytes of the cartridge and up for two.
Pulse:  lda RCART0
        lda RCART0
        lda RCART0
        lda RCART0
        rts
