; What each of these programs starts with: the machine set up, two screens
; that take turns, the buttons, sprites and writing. A program says whether
; it's UPRIGHT, brings this in first, and then has `Main`, which it goes to
; once everything's ready. A program can put the address of something to do
; when each line starts in `Raster`, and turn on Timer 0's interrupt.

        .include "lynx.inc"

ScreenA = $A000                 ; 8160 bytes each
ScreenB = $C000

; The first few places in memory
Ticks    = $00                  ; goes up with each picture
Ready    = $01                  ; there's a new one waiting to be shown
Drawing  = $02                  ; which screen's being drawn on
Held     = $04                  ; the buttons that are down,
Pressed  = $05                  ; and that have gone down since they were last looked at
Was      = $06
Raster   = $08
Text     = $0A
AtX      = $0C
AtY      = $0E
Pen      = $10
Size     = $11                  ; of letters: 1 is as they are
Digits   = $12
Seen     = $13
Random_  = $14
MusicAt  = $16
FREE     = $20                  ; and these are for the program

; print X, Y, PEN, TEXT, which ends with a 0
        .macro print x, y, pen, text
        lda #<\x
        sta AtX
        stz AtX+1
        lda #<\y
        sta AtY
        stz AtY+1
        lda #\pen
        sta Pen
        lda #<\text
        ldy #>\text
        jsr Print
        .endm
; draw LIST: sprites, each of which says where the next is
        .macro draw list
        lda #<\list
        ldy #>\list
        jsr Draw
        .endm

        * = $0400
        .run Start

Start:  sei
        cld
        ldx #$FF
        txs
        lda #$0C                ; memory where the boot ROM was, so there can be an interrupt of our own
        sta MAPCTL
        lda #<Interrupt
        sta IRQVECTOR
        lda #>Interrupt
        sta IRQVECTOR+1

        ldx #0
.zero:  stz 0,x
        stz MusicState,x
        inx
        bne .zero

        lda #$F3                ; Suzy
        sta SPRINIT
        lda #$04
        sta SPRSYS
        lda #1
        sta SUZYBUSEN
        stz SPRGO
        stz HOFF
        stz VOFF
        lda #$7F                ; so that what's in between goes to the nearest
        sta HSIZOFF
        sta VSIZOFF

        ldx #0                  ; no sound yet
.quiet: stz AUD0VOL,x
        stz AUD0CTLA,x
        stz AUD0OUT,x
        txa
        clc
        adc #8
        tax
        cmp #32
        bne .quiet
        stz MPAN
        stz MSTEREO

        lda #<Nothing
        sta Raster
        lda #>Nothing
        sta Raster+1
        lda #1
        sta Size
        sta Random_
        lda #>ScreenB
        sta Drawing+1
        lda #<ScreenA
        sta DISPADR
        lda #>ScreenA
        sta DISPADR+1
        lda #$FF
        sta INTRST
        lda TIM2CTLA            ; Timer 2 goes round once a picture
        ora #$80
        sta TIM2CTLA
        cli
        jmp Main

; What there is to do at the start of a line, or of a picture
Interrupt:
        pha
        lda INTSET
        lsr
        bcc .frame
        lda #1
        sta INTRST
        jmp (Raster)
.frame: and #2                  ; (it's moved along one)
        beq .done
        lda #4
        sta INTRST
        phx
        phy
        inc Ticks
        lda Ready
        beq .same
        lda Drawing             ; show the one that's just been drawn, and draw on the other
        sta DISPADR
        lda Drawing+1
        sta DISPADR+1
        eor #>(ScreenA ^ ScreenB)
        sta Drawing+1
        stz Ready
.same:  lda JOYSTICK
        tax
        eor Was
        stx Was
        stx Held
        and Held
        ora Pressed
        sta Pressed
        jsr MusicTick
        ply
        plx
.done:  pla
        rti
Nothing: pla
        rti

; Shows what's been drawn, and waits until there's another to draw on.
Flip:   inc Ready
.wait:  lda Ready
        bne .wait
        rts

; The buttons that have gone down since the last time this was asked
Buttons:
        sei
        lda Pressed
        stz Pressed
        cli
        rts

; Draws the list of sprites at A (low) and Y (high), and waits for it to be done.
Draw:   sta SCBNEXT
        sty SCBNEXT+1
        lda Drawing
        sta VIDBAS
        lda Drawing+1
        sta VIDBAS+1
        stz SDONEACK
        lda #1
        sta SPRGO
.wait:  stz CPUSLEEP            ; (an interrupt wakes it, and then it has to be let go on)
        lda SPRSYS
        lsr
        bcs .wait
        stz SDONEACK
        rts

; Clears it to pen A.
Clear:  sta ClearPen
        draw ClearSprite
        rts
ClearSprite:
        .byte $01, $90, $20     ; the sort that covers everything; as it is; hits nothing
        .word 0, OneDot, 0, 0, 160 << 8, 102 << 8
ClearPen: .byte 0, 0, 0, 0, 0, 0, 0, 0
OneDot: .byte 2, 0, 0

; Writes what's at A and Y, up to a 0, at AtX and AtY.
Print:  sta Text
        sty Text+1
.next:  lda (Text)
        beq .end
        jsr Letter
        inc Text
        bne .next
        inc Text+1
        bra .next
.end:   rts

; Writes the letter in A, and moves along.
Letter: sec
        sbc #' '
        sta MATHD
        lda #LETTERBYTES
        sta MATHB
        stz MATHA
.sum:   bit SPRSYS
        bmi .sum
        clc
        lda MATHH
        adc #<Font
        sta LetterData
        lda MATHG
        adc #>Font
        sta LetterData+1
        lda Pen
        sta LetterPen
        lda Size
        sta LetterWide+1
        sta LetterHigh+1
.if UPRIGHT
        sec                     ; seen as X across and Y down, that's
        lda #159
        sbc AtY
        sta LetterX
        lda #0
        sbc AtY+1
        sta LetterX+1
        lda AtX
        sta LetterY
        lda AtX+1
        sta LetterY+1
.else
        lda AtX
        sta LetterX
        lda AtX+1
        sta LetterX+1
        lda AtY
        sta LetterY
        lda AtY+1
        sta LetterY+1
.endif
        draw LetterSprite
        lda Size                ; six dots along, or as many times that as it's bigger
        asl
        sta Digits
        asl
        adc Digits
        adc AtX
        sta AtX
        bcc .on
        inc AtX+1
.on:    rts
LetterSprite:
.if UPRIGHT
        .byte $25, $90, $20     ; (each column goes down, which is to the left)
.else
        .byte $05, $90, $20
.endif
        .word 0
LetterData: .word 0
LetterX: .word 0
LetterY: .word 0
LetterWide: .word $100
LetterHigh: .word $100
LetterPen: .byte 0, 0, 0, 0, 0, 0, 0, 0

; Writes the number in A, whose halves are each a digit, or both of two of them if there's been one before.
Number: pha
        lsr
        lsr
        lsr
        lsr
        jsr .digit
        pla
        and #15
.digit: bne .some
        bit Seen
        bmi .some
        rts
.some:  ldx #$80
        stx Seen
        ora #'0'
        jmp Letter

; The colours at A (low) and Y (high): sixteen greens, then sixteen blues and reds.
Colours_:
        sta Text
        sty Text+1
        ldy #31
.next:  lda (Text),y
        sta GREEN0,y
        dey
        bpl .next
        rts

; A number nobody could guess, in A
Random: lda Random_
        asl
        rol Random_+1
        bcc .fine
        eor #$2D
.fine:  sta Random_
        eor Random_+1
        adc Ticks
        rts

        .include "font.inc"
        .include "music.inc"
