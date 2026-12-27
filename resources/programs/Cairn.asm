; Cairn: a pile of stones, for a Lynx that's held upright. A stone goes to and
; fro: press a button to let go of it. What hangs over is lost, so the next has
; less to sit on; dead centre, and nothing is. How high can it go?
;
; The console can't turn its picture, so everything here is drawn on its side.
; X and Y below are as they're seen: 102 across and 160 down.

        .title "Cairn"
        .turn left
        .eeprom 93C46

UPRIGHT = 1
        .include "lib/start.inc"
        .include "lib/eeprom.inc"

TALL    = 13                    ; how much higher each stone is
GROUND  = 138                   ; where the middle of the first goes
MOST    = 32                    ; wide

Height  = FREE                  ; how many there are, in two digits
Best    = FREE+1
Top     = FREE+2                ; which is the top one, going round eight
Sways   = FREE+3                ; where in its swing the next is
Quick   = FREE+4                ; and how fast that goes
StoneX  = FREE+5
StoneY  = FREE+6                ; how far down it is
Falling = FREE+7                ; how fast, or 0 if it's still going to and fro
Wide    = FREE+8
Lift    = FREE+9                ; how far the picture has still to go down
Leg     = FREE+10
Before  = FREE+11
Saying  = FREE+12
Hung    = FREE+13               ; the bit that broke off: where, how wide, and how far it's fallen
HungWide = FREE+14
HungY   = FREE+15
HungBy  = FREE+16
Count   = FREE+17
Over    = FREE+18
SeenX   = FREE+19
SeenY   = FREE+20
SeenWide = FREE+21
Shown   = FREE+22
Bottom  = FREE+23               ; how many are too far down to be seen

PileX   = $0340                 ; the last eight
PileWide = $0348

Main:   lda #<Colours
        ldy #>Colours
        jsr Colours_
        lda #0
        jsr LoadWord
        lda SaveWord
        sta Best
        lda SaveWord+1
        cmp #$5A
        beq Title
        stz Best

Title:  song Slow
        jsr NewPile
        lda #1
        sta Over
.loop:  jsr Swing
        jsr Scene
        lda #2
        sta Size
        print 22, 20, 15, Name
        print 21, 19, 1, Name
        lda #1
        sta Size
        print 12, 44, 1, Press
        jsr Flip
        jsr Buttons
        and #A_|B_
        beq .loop
        jsr NewPile

Play:   lda Falling
        beq .waiting
        jsr Fall
        bra .on
.waiting:
        jsr Swing
        jsr Buttons
        and #A_|B_
        beq .on
        lda #1
        sta Falling
.on:    jsr Scene
        jsr Flip
        lda SWITCHES
        lsr
        bcc .still
        jsr Wait
.still: lda Over
        beq Play

        lda #0
        ldy #0
        jsr PlaySong
        noise Tumble
        sec                     ; the best yet?
        lda Best
        cmp Height
        lda #0
        rol
        eor #1
        sta Before
        beq .kept
        lda Height
        sta Best
        sta SaveWord
        lda #$5A
        sta SaveWord+1
        lda #0
        jsr StoreWord
.kept:  lda #180
        sta Count
.ended: clc                     ; it goes on down past them all
        lda StoneY
        adc #3
        cmp #200
        bcs .gone
        sta StoneY
.gone:  jsr Scene
        lda #0
        jsr Say
        jsr Flip
        jsr Buttons
        and #A_|B_
        tax
        lda Count
        cmp #150
        bcs .soon
        txa
        bne .again
.soon:  dec Count
        bne .ended
.again: jmp Title

Say:    print 24, 50, 1, Down
        lda Before
        beq .end
        print 15, 62, 7, NewBest
.end:   rts

Wait:   print 33, 60, 1, Paused
        jsr Flip
        jsr .let
.wait:  lda SWITCHES
        lsr
        bcc .wait
.let:   lda SWITCHES
        lsr
        bcs .let
        rts

NewPile:
        stz Height
        stz Top
        stz Lift
        stz Saying
        stz HungWide
        stz Over
        stz Bottom
        lda #51
        sta PileX
        lda #40                 ; the first's wider, and there already
        sta PileWide
        lda #MOST
        sta Wide
        lda #2
        sta Quick
; Another stone, at the top
Next:   stz Falling
        lda #34
        sta StoneY
        rts

Swing:  clc
        lda Sways
        adc Quick
        sta Sways
        tax
        lda Swings,x
        sta StoneX
        rts

Fall:   clc
        lda StoneY
        adc Falling
        sta StoneY
        lda Ticks
        lsr
        bcc .same
        inc Falling
.same:  jsr TopY                ; is it there yet?
        sec
        sbc #TALL
        cmp StoneY
        beq .there
        bcc .there
        rts
.there: sta StoneY
        ldx Top
        sec                     ; how far out is it?
        lda StoneX
        sbc PileX,x
        sta Leg
        bcs .right
        eor #$FF
        inc
.right: cmp #3
        bcc .centre
        cmp Wide
        bcs .missed
        sta HungBy              ; that much is lost, on whichever side
        sta HungWide
        lda StoneY
        sta HungY
        sec
        lda Wide
        sbc HungBy
        cmp #5
        bcc .missed
        sta Wide
        lsr HungBy              ; and the middle of what's left is half as far out
        lda Leg
        bmi .left
        clc                     ; (hung over the right)
        lda PileX,x
        adc HungBy
        sta StoneX
        lda Wide
        lsr
        adc StoneX
        adc HungBy
        sta Hung
        bra .put
.left:  sec
        lda PileX,x
        sbc HungBy
        sta StoneX
        sta Hung
        lda Wide
        lsr
        adc HungBy
        sta Leg
        sec
        lda Hung
        sbc Leg
        sta Hung
.put:   noise Knock
        bra .on
.missed:
        lda #1
        sta Over
        rts
.centre: lda PileX,x
        sta StoneX
        lda #30
        sta Saying
        noise Ping
.on:    lda Top
        inc
        and #7
        sta Top
        tax
        lda StoneX
        sta PileX,x
        lda Wide
        sta PileWide,x
        sed
        clc
        lda Height
        adc #1
        sta Height
        cld
        bcc .fine
        lda #$99
        sta Height
.fine:  and #$03                ; quicker every four or so
        bne .steady
        lda Quick
        cmp #7
        bcs .steady
        inc Quick
.steady:
        lda Bottom              ; once there are five, the picture goes down to make room
        cmp #4
        bcc .room
        lda #TALL
        sta Lift
        bra .next
.room:  inc Bottom
.next:  jmp Next

; Where the middle of the top one is, in A
TopY:   lda Bottom
        eor #$FF
        inc
        clc
        adc #<GROUND/TALL       ; (so many stones up from the ground)
        tax
        lda StoneHighs,x
        sec
        sbc Lift
        rts

; MARK: Drawing

Scene:  lda #0
        jsr Clear
        draw HillsSprite
        lda Lift
        beq .settled
        dec Lift
.settled:
        ; The heron, who dips when one's put just right
        lda #<120
        ldx Saying
        beq .stood
        dec Saying
        lda #<122
.stood: sta SeenY
        lda #90
        sta SeenX
        jsr ToSide
        lda SeenX
        sta HeronY
        lda Turned
        sta HeronX
        draw HeronSprite

        jsr TopY                ; the pile, from the top
        sta SeenY
        ldx Top
        ldy Bottom
.each:  phx
        phy
        lda PileX,x
        sta SeenX
        lda PileWide,x
        sta SeenWide
        txa
        jsr Stone
        ply
        plx
        clc
        lda SeenY
        adc #TALL
        sta SeenY
        dex
        bpl .in
        ldx #7
.in:    dey
        bpl .each

        lda StoneX              ; the one that's going to go on it
        sta SeenX
        lda StoneY
        sta SeenY
        lda Wide
        sta SeenWide
        lda Top
        inc
        jsr Stone

        lda HungWide            ; and any bit that broke off
        beq .whole
        sta SeenWide
        lda Hung
        sta SeenX
        clc
        lda HungY
        adc #4
        sta HungY
        sta SeenY
        cmp #170
        bcc .falling
        stz HungWide
.falling:
        lda Top
        jsr Stone
.whole:
        print 3, 3, 1, High
        stz Seen
        lda Height
        jsr Both
        print 60, 3, 1, BestIs
        stz Seen
        lda Best
Both:   pha
        lsr
        lsr
        lsr
        lsr
        jsr Number.digit
        pla
        and #15
        ora #'0'
        jmp Letter

; Draws a stone at SeenX and SeenY, SeenWide across: grey or brown, by whether A is odd.
Stone:  ldx #<Grey
        ldy #>Grey
        lsr
        bcc .grey
        ldx #<Brown
        ldy #>Brown
.grey:  stx StoneData
        sty StoneData+1
        lda SeenWide            ; it's 32 wide as it is, so eight 256ths for each
        stz StoneTall+1
        asl
        asl
        asl
        rol StoneTall+1
        sta StoneTall
        lda SeenY
        cmp #168
        bcs .off
        jsr ToSide
        lda SeenX
        sta StoneAtY
        lda Turned
        sta StoneAtX
        lda Turned+1
        sta StoneAtX+1
        draw StoneSprite
.off:   rts
; What's SeenY down is this far along
Turned  = $0350
ToSide: sec
        lda #159
        sbc SeenY
        sta Turned
        lda #0
        sbc #0
        sta Turned+1
        rts

StoneSprite:
        .byte $C5, $10, $20
        .word 0
StoneData: .word 0
StoneAtX: .word 0
StoneAtY: .word 0, $E0
StoneTall: .word 0
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
HeronSprite:
        .byte $C5, $10, $20
        .word 0, Heron
HeronX: .word 0
HeronY: .word 0, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
HillsSprite:
        .byte $C1, $10, $20
        .word 0, Hills, 0, 0, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF

; Where stones go, up from the ground
StoneHighs:
n = 0
        .repeat 11
        .byte GROUND - (10 - n) * TALL
n = n + 1
        .endrepeat
Swings: .sine 256, 34, 51

Name:   .text "CAIRN", 0
Press:  .text "Press a button", 0
Down:   .text "Over it goes", 0
NewBest: .text "Highest yet!", 0
Paused: .text "Paused", 0
High:   .text "High ", 0
BestIs: .text "Best ", 0

; MARK: What's heard

Knock:  .byte $1A, $0C, 90, 1, 30, 9, 10
Ping:   .byte $38, $20, 14, 3, 70, 0, 30
Tumble: .byte $1B, $95, 100, 1, 40, 4, 50

Slow:   .byte 14
        .word SlowTop, 0, SlowBass, 0
SlowTop: .byte $38, $20, $07, 11, 7, 48
        .notes 1, 12, "A4 - C5 - E5 - | D5 - - - B4 - | G4 - B4 - D5 - | C5 - - - - ."
        .notes 1, 12, "F5 - E5 - D5 - | E5 - C5 - A4 - | B4 - D5 - G#4 - | A4 - - - - ."
SlowBass: .byte $3A, $20, $07, 14, 9, 48
        .notes 4, 12, "A2 - E3 - A3 - | G2 - D3 - G3 - | E2 - B2 - E3 - | A2 - E3 - A3 -"
        .notes 4, 12, "D3 - A3 - D3 - | A2 - E3 - A3 - | E2 - B2 - E3 - | A2 - - - - ."

        .include "lib/cairn.inc"
