use airwindows_manual::Entry;

/// Entries to append to the suite manual, in the same order as [crate::entries].
pub static MANUAL: &[Entry] = &[
    Entry::extension(
        0,
        &super::clip_only3_mod::DESCRIPTOR.metadata,
        "clip_only3_mod",
        "Clipping",
        "Rounds consecutive clipped peaks separately and offers a moving ceiling for sharp attacks.",
        "Use a trim before the plug-in to drive a snare until the loudest hits start to clip. Compare Moving Ceiling at Off and On. Listen for extra rounding where the waveform rises or falls sharply. Match the listening level after the clipper and back off the input trim if the attack gets lost.",
        "Each channel holds a sample long enough to check what follows it. With Moving Ceiling set to On, the steeper change on either side of that sample sets a second limit. The limit fades in or out over 5 ms. Both modes have the same delay.",
    ),
    Entry::extension(
        1,
        &super::madoggy::DESCRIPTOR.metadata,
        "madoggy",
        "Distortion",
        "A mixer preamp with two bass responses and switchable oversampling for the distortion.",
        "Stop playback before changing Oversampling so the host can update delay compensation. Start with Input Circuit on 1202 and Oversampling at 4×, the defaults. Loop a bass line, raise Input Trim, and lower Output Pad to match bypass. Switch to Mackity and compare the lowest notes. The 1202 response comes from the MS1202 schematic and hasn’t been verified against hardware.",
        "Both circuits use the rsMackity drive curve. In 1202, Input Trim also changes the bass response ahead of saturation. Oversampling runs the saturation stage faster to reduce aliasing. The plug-in reports 0, 64, 80, or 84 samples of delay at 1×, 2×, 4×, or 8× respectively.",
    ),
    Entry::extension(
        2,
        &super::slew4_mod::DESCRIPTOR.metadata,
        "slew4_mod",
        "Brightness",
        "Softens brittle attacks while preserving the full high end of the dry signal.",
        "On a hi-hat loop, start with Slew Reduction at 0%. Raise it toward 50% and listen for less edge on the stick strike while the open hat still rings. Return to 0% to compare with the dry sound at the same delay.",
        "The plug-in smooths each channel at four times the project rate below 88.2 kHz and twice the rate at 88.2 kHz or above. A low-pass filter acts only on the difference between the smoothed and original signals. The plug-in adds that filtered change to the delayed original. At 48 kHz, the delay is 94 samples even at 0% Slew Reduction.",
    ),
    Entry::extension(
        3,
        &super::texture_phase::DESCRIPTOR.metadata,
        "texture_phase",
        "Filter",
        "Separates the ring of a note from its attack and the wash around it.",
        "Loop a ride cymbal recorded in a room. Leave Body and Attack at 0 dB and turn Texture down to −12 dB. Listen past the stick strike for the pitch that hangs in the air. Bring Texture back up until the room sounds natural. To compare with rsTextureKalman, use the same settings while Body and Texture are still apart.",
        "A rise in stereo energy selects Attack. Regular changes in phase steer the rest toward Body and irregular changes toward Texture. Memory sets the averaging time. Smoothing across nearby frequencies reduces whistles in the decay. Both channels share the gains. At 0 dB on all three levels, the output is the input delayed by one analysis window.",
    ),
    Entry::extension(
        4,
        &super::texture_kalman::DESCRIPTOR.metadata,
        "texture_kalman",
        "Filter",
        "A predictive filter lets you bring out the scrape of a string against the steady part of a note.",
        "Loop a picked guitar part with a slide between two notes. Leave Attack and Texture at 0 dB and lower Body to −12 dB. Listen for the pick and the scrape of fingers along the string. Lengthen Memory and listen to how much of the slide comes through. Try rsTexturePhase at the same settings.",
        "A rise in stereo energy selects Attack. A Kalman filter predicts the level and phase in each band. Errors averaged over the Memory interval steer unpredictable sound toward Texture and steadier sound toward Body. Both channels share the gains. At 0 dB on all three levels, the output is the input delayed by one analysis window.",
    ),
    Entry::extension(
        5,
        &super::spectral_ruin::DESCRIPTOR.metadata,
        "spectral_ruin",
        "Distortion",
        "Crushes a drum loop into noise and lets you bring back the pitch of the kick.",
        "Turn down your monitors first. Loop a break with a snare roll over a bass line. Leave Tune at 187.5 Hz and Dry/Wet at 100%. Raise Drive slowly, then turn Ruin all the way up. With Restore at 100%, move Link from 0% to 100% and listen to the hiss between snare hits. Try the default 36%. Use a trim after the plug-in to match levels as you lower Restore to 0% for the original crush.",
        "Drive multiplies the input by up to 64. Tune sets the spacing between frequency bins. The louder channel sets the clipping gain for both. At 50%, Ruin folds peaks back toward zero. Above 50% it also shifts their phase. Restore blends in a version that follows the input in seven bands. The two lowest can reverse polarity in both channels together to follow the bass waveform. Link blends the five gains above 300 Hz toward a single gain. Dry/Wet mixes in the original input last. There’s no lookahead or added delay.",
    ),
];
