; Updraft: a glider, over the sea. Go through the rings and stay out of the
; storms. Rings in a row are worth more and more; three storms and you're down.
; Your best is kept, as it would be in a cartridge.
;
; Everything that's coming is a sprite the same few sizes in memory, that
; Suzy makes bigger as it gets nearer.

        .title "Updraft"
        .eeprom 93C46

UPRIGHT = 0
        .include "lib/start.inc"
        .include "lib/eeprom.inc"

; What's coming: eight things, one after another, all at the same speed. So whichever's next to go was the first to
; come, and going round from the last to come draws them farthest first.
THINGS  = 8
FAR     = 96                    ; how far off they start
NEAR    = 8                     ; and where you are

Best    = FREE                  ; numbers to be read, so two digits to a byte: the last first
Score   = FREE+3
Chain   = FREE+6                ; rings in a row
Lives   = FREE+7
PlaneX  = FREE+8                ; where the glider is, from the middle, and how fast it's going
PlaneY  = FREE+10
SpeedX  = FREE+12
SpeedY  = FREE+14
First   = FREE+16               ; the next that'll get here
Speed   = FREE+17               ; how fast they come, in sixteenths
Part    = FREE+18               ; sixteenths left over
Steps   = FREE+19               ; how far they came this time
Safe    = FREE+20               ; nothing can hurt it for this long
Gap     = FREE+21               ; until another
Scale   = FREE+22
Off     = FREE+24
Thing   = FREE+26
Rings   = FREE+27               ; how many so far, which makes it faster
Saying  = FREE+28               ; what was last scored, for this long
Worth   = FREE+29
CameraX = FREE+30
CameraY = FREE+32
Over    = FREE+34
Night   = FREE+35
Count   = FREE+36
WaveAt  = FREE+37

; Each of the things
Kind    = $0340                 ; 0 for nothing, 1 for a ring, 2 for a storm
Away    = $0348
ThingX  = $0350                 ; from the middle
ThingXH = $0358
ThingY  = $0360
ThingYH = $0368

; times A: Scale x Off / 256, with signs, in A and Y
Times:  lda #$84                ; (with signs, and clear what it complained of)
        sta SPRSYS
        lda Scale
        sta MATHD
        lda Scale+1
        sta MATHC
        lda Off
        sta MATHB
        lda Off+1
        sta MATHA
.sum:   bit SPRSYS
        bmi .sum
        lda #$04
        sta SPRSYS
        lda MATHG
        ldy MATHF
        rts

Main:   lda #<Colours
        ldy #>Colours
        jsr Colours_
        lda #<SkyLine
        sta Raster
        lda #>SkyLine
        sta Raster+1
        jsr ShowDay
        lda TIM0CTLA
        ora #$80
        sta TIM0CTLA

        ; The best so far, if there's been one: its other half is there to tell that from nothing
        lda #0
        jsr LoadWord
        lda SaveWord
        sta Best
        lda SaveWord+1
        sta Best+1
        lda #1
        jsr LoadWord
        lda SaveWord
        sta Best+2
        lda SaveWord+1
        cmp #$5A
        beq Title
        stz Best
        stz Best+1
        stz Best+2

; MARK: Before it starts

Title:  song Calm
        jsr NewGame
        stz Lives
.loop:  jsr Fly                 ; (nothing's there to steer it, so it goes on its own)
        jsr Scene
        lda #2
        sta Size
        print 39, 14, 14, Name
        print 38, 13, 15, Name
        lda #1
        sta Size
        lda Ticks
        and #32
        beq .best
        print 38, 72, 15, Go
.best:  print 47, 88, 4, BestIs
        ldx #Best
        jsr ShowNumber
        jsr Flip
        jsr Buttons
        and #A_|B_
        beq .loop

        lda Ticks
        sta Random_+1
        jsr NewGame
        song Flight

; MARK: Playing

Play:   jsr Steer
        jsr Fly
        jsr Scene
        jsr Panel
        jsr Flip
        lda SWITCHES
        lsr
        bcc .on
        jsr Wait
.on:    lda Lives
        bne Play

; Down it goes
        song 0
        noise Splash
        lda Score+2             ; is that the best there's been?
        cmp Best+2
        bne .told
        lda Score+1
        cmp Best+1
        bne .told
        lda Score
        cmp Best
.told:  lda #0
        rol
        sta Over
        beq .kept
        lda Score
        sta Best
        sta SaveWord
        lda Score+1
        sta Best+1
        sta SaveWord+1
        lda #0
        jsr StoreWord
        lda Score+2
        sta Best+2
        sta SaveWord
        lda #$5A
        sta SaveWord+1
        lda #1
        jsr StoreWord
.kept:  lda #200
        sta Count
.falling:
        clc
        lda PlaneY
        adc #1
        cmp #66
        bcs .down
        sta PlaneY
.down:  jsr Scene
        jsr Panel
        lda #2
        sta Size
        print 27, 30, 14, Ended
        print 26, 29, 15, Ended
        lda #1
        sta Size
        lda Over
        beq .plain
        print 41, 50, 8, NewBest
.plain: jsr Flip
        jsr Buttons
        and #A_|B_
        tax
        lda Count
        cmp #160
        bcs .slow
        txa
        bne .again
.slow:  dec Count
        bne .falling
.again: jmp Title

; Paused, until it's pressed again
Wait:   print 62, 40, 15, Paused
        jsr Flip
        jsr .let
.wait:  lda SWITCHES
        lsr
        bcc .wait
.let:   lda SWITCHES
        lsr
        bcs .let
        rts

NewGame:
        stz Score
        stz Score+1
        stz Score+2
        stz Chain
        stz Rings
        stz Saying
        stz Night
        stz PlaneX
        stz PlaneX+1
        stz PlaneY
        stz PlaneY+1
        stz SpeedX
        stz SpeedX+1
        stz SpeedY
        stz SpeedY+1
        stz First
        stz Part
        stz Gap
        lda #60
        sta Safe
        lda #3
        sta Lives
        lda #14
        sta Speed
        ldx #THINGS-1
.none:  stz Kind,x
        dex
        bpl .none
        jmp ShowDay

; Which way it's to go. The speed it's going goes towards what's asked for.
Steer:  ldx #0
        lda Held
        and #LEFT_
        beq .notleft
        ldx #<-40
.notleft:
        lda Held
        and #RIGHT_
        beq .across
        ldx #40
.across: txa
        ldx #0
        jsr Towards
        ldx #0
        lda Held
        and #UP_
        beq .notup
        ldx #<-32
.notup: lda Held
        and #DOWN_
        beq .down
        ldx #32
.down:  txa
        ldx #SpeedY-SpeedX
; SpeedX or SpeedY goes an eighth of the way to A.
Towards:
        sec
        sbc SpeedX,x
        cmp #$80
        ror
        cmp #$80
        ror
        cmp #$80
        ror
        bne .some
        sta SpeedX,x            ; (near enough)
        lda #0
        bra .stay
.some:  clc
        adc SpeedX,x
.stay:  sta SpeedX,x
        rts

; Moves the glider and all that's coming.
Fly:    lda Lives
        bne .steered
        ldx Ticks
        lda Sway,x
        sta SpeedX
.steered:
        ldx #0
        lda #100
        jsr .move
        ldx #SpeedY-SpeedX
        lda #52
        jsr .move
        ; What's seen moves half as far as the glider
        lda PlaneX+1
        cmp #$80
        ror
        sta CameraX+1
        lda PlaneX
        ror
        sta CameraX
        lda PlaneY+1
        cmp #$80
        ror
        sta CameraY+1
        lda PlaneY
        ror
        sta CameraY

        lda Safe
        beq .hurt
        dec Safe
.hurt:  lda Saying
        beq .said
        dec Saying
.said:  clc
        lda Part
        adc Speed
        tax
        and #15
        sta Part
        txa
        lsr
        lsr
        lsr
        lsr
        sta Steps
        clc
        adc WaveAt
        sta WaveAt

        ldx #THINGS-1
.each:  lda Kind,x
        beq .next
        sec
        lda Away,x
        sbc Steps
        sta Away,x
        cmp #NEAR
        bcs .next
        phx
        jsr Arrived
        plx
        stz Kind,x
.next:  dex
        bpl .each

        sec                     ; time for another?
        lda Gap
        sbc Steps
        sta Gap
        bcs .end
        lda #16
        sta Gap
        jmp Another
.end:   rts

; PlaneX or PlaneY, by its speed in eighths, and no farther than A either way
.move:  sta Count
        lda SpeedX,x
        cmp #$80
        ror
        cmp #$80
        ror
        cmp #$80
        ror
        ldy #0
        cmp #$80
        bcc .plus
        dey
.plus:  clc
        adc PlaneX,x
        sta PlaneX,x
        tya
        adc PlaneX+1,x
        sta PlaneX+1,x
        bmi .left
        lda PlaneX,x
        cmp Count
        bcc .fine
        lda Count
        sta PlaneX,x
        rts
.left:  lda Count
        eor #$FF
        cmp PlaneX,x
        bcc .fine
        sta PlaneX,x
.fine:  rts

; Another ring, or a storm, takes the place of the one that went longest ago.
Another:
        ldx First
        lda Kind,x
        bne .end
        jsr Random
        ldy Lives
        beq .ring               ; (there are no storms before it starts)
        and #3
        cmp #1                  ; one in four
        beq .storm
.ring:  lda #1
        bra .kind
.storm: lda #2
.kind:  sta Kind,x
        lda #FAR
        sta Away,x
        ; Somewhere near where it can get to: rings nearer the middle than storms, which go for you.
        jsr Random
        and #127
        sec
        sbc #64
        sta ThingX,x
        jsr Sign
        sta ThingXH,x
        jsr Random
        and #63
        sec
        sbc #36
        sta ThingY,x
        jsr Sign
        sta ThingYH,x
        lda Kind,x
        lsr
        bcs .placed
        lda PlaneX
        sta ThingX,x
        lda PlaneX+1
        sta ThingXH,x
.placed:
        inx
        cpx #THINGS
        bne .first
        ldx #0
.first: stx First
.end:   rts
Sign:   asl
        lda #0
        bcc .plus
        dec
.plus:  rts

; Thing X has got to where the glider is: was it hit?
Arrived:
        lda Lives
        beq .out
        sec                     ; how far away it was, across
        lda ThingX,x
        sbc PlaneX
        sta Off
        lda ThingXH,x
        sbc PlaneX+1
        jsr Size_
        cmp #26
        bcs Missed
        sec
        lda ThingY,x
        sbc PlaneY
        sta Off
        lda ThingYH,x
        sbc PlaneY+1
        jsr Size_
        cmp #20
        bcs Missed
        lda Kind,x
        lsr
        bcc .storm

        lda Chain               ; ten for the first, and ten more for each after, up to 90
        cmp #9
        bcs .most
        inc Chain
.most:  lda Chain
        asl
        asl
        asl
        asl
        sta Worth
        sed
        clc
        adc Score
        sta Score
        lda Score+1
        adc #0
        sta Score+1
        lda Score+2
        adc #0
        sta Score+2
        cld
        lda #40
        sta Saying
        noise Chime
        inc Rings
        lda Rings
        and #7
        bne .out
        lda Speed               ; every eight it's faster, up to twice a picture; and later it's evening
        cmp #40
        bcs .fast
        inc Speed
        inc Speed
.fast:  lda Rings
        cmp #24
        bne .out
        jmp ShowNight
.out:   rts

.storm: lda Safe
        bne .out
        dec Lives
        stz Chain
        lda #90
        sta Safe
        noise Thunder
        rts
Missed: lda Kind,x
        lsr
        bcc .out
        stz Chain
.out:   rts
; How big a number is, whichever way it goes: high half in A, low in Off; and no more than 255
Size_:  bmi .minus
        bne .big
        lda Off
        rts
.minus: cmp #$FF
        bne .big
        lda Off
        beq .big
        eor #$FF
        inc
        rts
.big:   lda #255
        rts

; MARK: Drawing

Scene:  lda #0
        jsr Clear
        jsr Waves
        ldx First               ; the last to come is the one before that
        ldy #THINGS
.each:  dex
        bpl .in
        ldx #THINGS-1
.in:    phx
        phy
        lda Kind,x
        beq .none
        jsr DrawThing
.none:  ply
        plx
        dey
        bne .each

        ; The glider's shadow on the water, then the glider, which blinks while it can't be hurt
        clc
        lda CameraX
        adc #80
        sta SpotX
        lda CameraX+1
        adc #0
        sta SpotX+1
        draw SpotSprite
        lda Safe
        and #4
        beq .there
        lda Lives
        bne .gone
.there: clc
        lda CameraX
        adc #80
        sta PlaneAtX
        lda CameraX+1
        adc #0
        sta PlaneAtX+1
        clc
        lda CameraY
        adc #52
        sta PlaneAtY
        lda CameraY+1
        adc #0
        sta PlaneAtY+1
        ldx #<Glider            ; leaning, if it's going across
        ldy #>Glider
        lda #$C5
        sta PlaneSprite
        lda SpeedX
        bmi .left
        cmp #12
        bcc .level
        lda #$E5
        sta PlaneSprite
        bra .leaning
.left:  cmp #<-12
        bcs .level
.leaning:
        ldx #<Banked
        ldy #>Banked
.level: stx PlaneData
        sty PlaneData+1
        draw PlaneSprite
.gone:  rts

; One of them: its place from the middle, less where you're looking from, made bigger as it comes.
DrawThing:
        ldy Away,x
        lda Sizes,y
        sta Scale
        lda SizesHigh,y
        sta Scale+1
        sta ThingWide+1
        sta ThingTall+1
        lda Scale
        sta ThingWide
        sta ThingTall
        lda Kind,x
        lsr
        lda #<Ring
        ldy #>Ring
        bcs .which
        lda #<Cloud
        ldy #>Cloud
.which: sta ThingData
        sty ThingData+1
        stx Thing
        sec
        lda ThingX,x
        sbc CameraX
        sta Off
        lda ThingXH,x
        sbc CameraX+1
        sta Off+1
        jsr Times
        clc
        adc #80
        sta ThingAtX
        tya
        adc #0
        sta ThingAtX+1
        ldx Thing
        sec
        lda ThingY,x
        sbc CameraY
        sta Off
        lda ThingYH,x
        sbc CameraY+1
        sta Off+1
        jsr Times
        clc
        adc #52
        sta ThingAtY
        tya
        adc #0
        sta ThingAtY+1
        draw ThingSprite
        ldx Thing
        lda Kind,x
        lsr
        bcs .end
        lda Ticks               ; lightning, now and then
        and #28
        bne .end
        lda #<Bolt
        sta ThingData
        lda #>Bolt
        sta ThingData+1
        clc                     ; under it
        lda ThingWide+1
        adc #0
        asl
        asl
        asl
        asl
        adc #10
        adc ThingAtY
        sta ThingAtY
        bcc .same
        inc ThingAtY+1
.same:  draw ThingSprite
.end:   rts

; Stripes across the water, coming nearer.
Waves:  ldx #5
.next:  phx
        txa
        asl
        asl
        asl
        asl                     ; each 16 behind the last
        sta Off
        sec
        lda WaveAt
        eor #$FF
        adc Off
        and #$5F
        cmp #64
        bcc .near
        sbc #32
.near:  clc
        adc #NEAR
        tay
        lda Sizes,y
        sta Scale
        lda SizesHigh,y
        sta Scale+1
        lda #36                 ; the water's this far down
        sta Off
        stz Off+1
        jsr Times
        cpy #0
        bne .off
        clc
        adc #72
        bcs .off
        cmp #102
        bcs .off
        sta WaveY
        lda Scale               ; as wide as it's near
        sta WaveWide
        lda Scale+1
        asl WaveWide
        rol
        asl WaveWide
        rol
        sta WaveWide+1
        lda Off
        plx
        phx
        stz Off+1
        sec
        lda WavesX,x
        sbc CameraX
        sta Off
        lda #0
        sbc CameraX+1
        sta Off+1
        jsr Times
        clc
        adc #60
        sta WaveX
        tya
        adc #0
        sta WaveX+1
        draw WaveSprite
.off:   plx
        dex
        bpl .next
        rts
WavesX: .byte 10, 90, 40, 120, 70, 20

; The score, how many lives, and what the last ring was worth
Panel:  print 3, 2, 14, Blank
        lda #3
        sta AtX
        lda #15
        sta Pen
        ldx #Score
        jsr ShowNumber
        ldx Lives
        beq .none
        lda #146
.life:  sta LifeX
        phx
        pha
        draw LifeSprite
        pla
        plx
        sec
        sbc #26
        dex
        bne .life
.none:  lda Saying
        beq .end
        sta Off                 ; rising
        lsr
        clc
        adc #14
        sta AtY
        lda #72
        sta AtX
        lda #8
        sta Pen
        lda #'+'
        jsr Letter
        stz Seen
        lda Worth
        jsr Number
.end:   rts
; The number whose three bytes are at X
ShowNumber:
        stz Seen
        lda 2,x
        phx
        jsr Number
        plx
        lda 1,x
        phx
        jsr Number
        plx
        lda 0,x
        pha
        lsr
        lsr
        lsr
        lsr
        jsr Number.digit
        pla
        and #15
        ora #'0'                ; (the last's there even if it's nothing)
        jmp Letter

; When each line starts: the sky and the sea are all one pen
SkyLine:
        phx
        lda TIM2CNT
        eor #$FF
        sec
        adc #101
        cmp #102
        bcs .off
        tax
.green: lda SkyGreen,x
        sta GREEN0
.rest:  lda SkyRest,x
        sta BLUERED0
.off:   plx
        pla
        rti
; (Which sky it is goes into the instructions.)
ShowDay:
        lda #<SkyGreen
        ldx #>SkyGreen
        ldy #<SkyRest
        sta SkyLine.green+1
        stx SkyLine.green+2
        sty SkyLine.rest+1
        lda #>SkyRest
        sta SkyLine.rest+2
        rts
ShowNight:
        lda #<DuskGreen
        ldx #>DuskGreen
        ldy #<DuskRest
        sta SkyLine.green+1
        stx SkyLine.green+2
        sty SkyLine.rest+1
        lda #>DuskRest
        sta SkyLine.rest+2
        rts

; How big something is, in 256ths, by how far off
n = 0
Sizes:
        .repeat 112
        .byte <(256 * 14 / (n + 6))
n = n + 1
        .endrepeat
n = 0
SizesHigh:
        .repeat 112
        .byte >(256 * 14 / (n + 6))
n = n + 1
        .endrepeat
Sway:   .sine 256, 20

ThingSprite:
        .byte $C5, $10, $20
        .word 0
ThingData: .word 0
ThingAtX: .word 0
ThingAtY: .word 0
ThingWide: .word 0
ThingTall: .word 0
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
PlaneSprite:
        .byte $C5, $10, $20
        .word 0
PlaneData: .word 0
PlaneAtX: .word 0
PlaneAtY: .word 0, $100, $100
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF
SpotSprite:
        .byte $05, $10, $20
        .word 0, Spot
SpotX:  .word 0, 96, $100, $100
        .byte $0E, 0, 0, 0, 0, 0, 0, 0
WaveSprite:
        .byte $05, $10, $20
        .word 0, Wave
WaveX:  .word 0
WaveY:  .word 0
WaveWide: .word 0, $100
        .byte $02, 0, 0, 0, 0, 0, 0, 0
LifeSprite:
        .byte $C5, $10, $20
        .word 0, Glider
LifeX:  .word 0, 8, $80, $90
        .byte $01, $23, $45, $67, $89, $AB, $CD, $EF

Name:   .text "UPDRAFT", 0
Go:     .text "Press A to fly", 0
BestIs: .text "Best ", 0
Ended:  .text "SPLASHDOWN", 0
NewBest: .text "Your best yet!", 0
Paused: .text "Paused", 0
Blank:  .text 0

; MARK: What's heard

Chime:  .byte $38, $20, 14, 2, 94, <-3, 22
Thunder: .byte $1B, $95, 110, 1, 90, 5, 60
Splash: .byte $1A, $95, 90, 1, 30, 3, 80

Calm:   .byte 10
        .word CalmTop, CalmMiddle, CalmBass, 0
CalmTop: .byte $38, $20, $07, 11, 9, 64
        .notes 1, 12, "G5 - - - E5 - - - | A5 - - - G5 - - - | E5 - F5 - G5 - - - | D6 - - - - - . -"
        .notes 1, 12, "C6 - - - A5 - - - | G5 - - - E5 - - - | F5 - A5 - G5 - F5 - | E5 - - - - - . -"
CalmMiddle: .byte $39, $20, $07, 8, 4, 32
        .notes 2, 12, "C4 E4 G4 E4 C4 E4 G4 E4 | F3 A3 C4 A3 G3 B3 D4 B3"
        .notes 2, 12, "A3 C4 E4 C4 E3 G3 B3 G3 | F3 A3 C4 A3 G3 B3 D4 B3"
CalmBass: .byte $3B, $20, $07, 15, 7, 32
        .notes 8, 12, "C2 - - - - - G1 - | F1 - - - G1 - - - | A1 - - - E1 - - - | F1 - - - G1 - - -"

Flight: .byte 7
        .word FlightTop, FlightMiddle, FlightBass, FlightDrum
FlightTop: .byte $38, $20, $07, 12, 5, 64
        .notes 1, 12, "E5 - G5 - C6 - - B5 | A5 - G5 - E5 - G5 - | A5 - C6 - F6 - - E6 | D6 - - - B5 - G5 -"
        .notes 1, 12, "C6 - B5 - A5 - - G5 | A5 - C6 - E6 - D6 - | C6 - A5 - B5 - G5 - | C6 - - - - - . -"
FlightMiddle: .byte $39, $20, $07, 8, 2, 64
        .notes 2, 12, "G4 . G4 E4 . E4 G4 . | E4 . E4 C4 . C4 E4 . | A4 . A4 F4 . F4 A4 . | G4 . G4 D4 . D4 G4 ."
        .notes 2, 12, "E4 . E4 C4 . C4 E4 . | E4 . E4 C4 . C4 E4 . | A4 . A4 F4 . G4 D4 . | G4 . G4 E4 . E4 G4 ."
FlightBass: .byte $3B, $20, $07, 15, 3, 64
        .notes 8, 12, "C2 - C2 G1 - G1 C2 - | A1 - A1 E1 - E1 A1 - | F1 - F1 C2 - C2 F1 - | G1 - G1 G1 - A1 B1 -"
        .notes 8, 12, "A1 - A1 E1 - E1 A1 - | A1 - A1 E1 - E1 A1 - | F1 - F1 F1 - G1 G1 - | C2 - C2 G1 - G1 C2 -"
; Two sorts of tap: these aren't notes, just how fast the noise is
FlightDrum: .byte $1A, $95, $01, 22, 1, 8
        .byte 60, 0, 6, 0, 14, 0, 6, 6

        .include "lib/updraft.inc"
