; Music for the four channels, and a noise at a time on the last.
;
; A song:  .byte PICTURES TO A STEP
;          .word a track for each of the four channels, or 0
; A track: .byte CLOCK, FEEDBACK, SHAPE, LOUDNESS, PICTURES TO FADE BY ONE, STEPS BEFORE IT GOES ROUND
;          .notes ... with a dash to go on, and a dot for silence
; The clock's $18 for a count each microsecond, $19 for two, $1A for four and so on, with $20 more for a
; softer sound that needs less loudness. Feedback of $20 makes waves of 12 steps, whose first six are the shape.
;
; A noise: .byte CLOCK, FEEDBACK, LOUDNESS, PICTURES TO FADE BY ONE, COUNT, WHAT TO ADD TO IT EACH PICTURE, PICTURES

MusicState = $0300              ; eight bytes for each channel, as the channels have
TrackLow  = MusicState
TrackHigh = MusicState+1
StepAt    = MusicState+2
Loud      = MusicState+3
FadeIn    = MusicState+4
Playing   = MusicState+32       ; and one of each of these
Tempo     = MusicState+33
UntilStep = MusicState+34
FxLeft    = MusicState+35
FxAdd     = MusicState+36
FxCount   = MusicState+37
FxLoud    = MusicState+38
FxFade    = MusicState+39
FxFading  = MusicState+40

        .macro song which
        lda #<\which
        ldy #>\which
        jsr PlaySong
        .endm
        .macro noise which
        lda #<\which
        ldy #>\which
        jsr PlayNoise
        .endm

; Plays the song at A and Y; or with nothing in Y, stops.
PlaySong:
        php
        sei
        sta MusicAt
        sty MusicAt+1
        sty Playing
        ldx #24
.quiet: stz AUD0VOL,x
        txa
        sec
        sbc #8
        tax
        bpl .quiet
        cpy #0
        beq .end
        lda (MusicAt)
        sta Tempo
        lda #1
        sta UntilStep
        ldy #1
        ldx #0
.track: lda (MusicAt),y
        sta TrackLow,x
        iny
        lda (MusicAt),y
        sta TrackHigh,x
        iny
        stz StepAt,x
        stz Loud,x
        txa
        clc
        adc #8
        tax
        cpx #32
        bne .track
.end:   plp
        rts

; Makes the noise at A and Y.
PlayNoise:
        php
        sei
        sta MusicAt
        sty MusicAt+1
        ldy #1
        lda (MusicAt),y
        sta AUD0FEED+24
        iny
        lda (MusicAt),y
        sta FxLoud
        sta AUD0VOL+24
        iny
        lda (MusicAt),y
        sta FxFade
        sta FxFading
        iny
        lda (MusicAt),y
        sta FxCount
        sta AUD0BKUP+24
        iny
        lda (MusicAt),y
        sta FxAdd
        iny
        lda (MusicAt),y
        sta FxLeft
        stz AUD0OUT+24
        lda #1
        sta AUD0SHIFT+24
        stz AUD0MISC+24
        lda (MusicAt)
        sta AUD0CTLA+24
        plp
        rts

; Each picture
MusicTick:
        lda FxLeft
        beq .music
        dec FxLeft
        bne .going
        stz AUD0VOL+24
        stz Loud+24
        bra .music
.going: clc
        lda FxCount
        adc FxAdd
        sta FxCount
        sta AUD0BKUP+24
        dec FxFading
        bne .music
        lda FxFade
        sta FxFading
        lda FxLoud
        beq .music
        dec
        sta FxLoud
        sta AUD0VOL+24

.music: lda Playing
        bne .on
        rts
.on:    dec UntilStep
        php
        bne .same
        lda Tempo
        sta UntilStep
.same:  ldx #24
.channel:
        lda TrackHigh,x
        beq .next
        cpx #24                 ; (a noise has the last to itself)
        bne .mine
        lda FxLeft
        bne .next
.mine:  sta MusicAt+1
        lda TrackLow,x
        sta MusicAt
        plp
        php
        bne .fade
        jsr Step
        bra .next
.fade:  lda Loud,x
        beq .next
        dec FadeIn,x
        bne .next
        ldy #4
        lda (MusicAt),y
        sta FadeIn,x
        dec Loud,x
        lda Loud,x
        sta AUD0VOL,x
.next:  txa
        sec
        sbc #8
        tax
        bpl .channel
        plp
        rts

; The next step of a track
Step:   lda StepAt,x
        inc StepAt,x
        clc
        adc #6
        tay
        lda (MusicAt),y         ; the note
        pha
        ldy #5
        lda StepAt,x
        cmp (MusicAt),y
        bne .on
        stz StepAt,x
.on:    pla
        beq .rest
        cmp #1
        beq .end
        sta AUD0BKUP,x
        ldy #1
        lda (MusicAt),y
        sta AUD0FEED,x
        iny
        lda (MusicAt),y
        sta AUD0SHIFT,x
        stz AUD0MISC,x
        stz AUD0OUT,x
        iny
        lda (MusicAt),y
        sta Loud,x
        sta AUD0VOL,x
        iny
        lda (MusicAt),y
        sta FadeIn,x
        lda (MusicAt)
        sta AUD0CTLA,x
.end:   rts
.rest:  stz Loud,x
        stz AUD0VOL,x
        rts
