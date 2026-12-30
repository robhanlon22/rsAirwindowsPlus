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
        "The clipper holds each sample long enough to check what follows it. With Moving Ceiling set to On, the steeper change on either side of that sample sets a second limit. The limit fades in or out over 5 ms. Both modes have the same delay.",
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
        "Separates sustained sound, attacks and texture using phase continuity between successive spectra.",
        "Start with all three levels at 0 dB. On a drum room or a plucked instrument, lower Texture by 3 dB to hear how this detector treats the wash. Attack uses the same detector in both versions. Lengthen Memory to average predictability over a longer interval.",
        "A rise in stereo energy selects Attack. The detector uses recent phase changes to divide the rest between Body and Texture. It smooths that split over time and across nearby frequencies to reduce whistles in cymbal and room tails. Extreme solos can still sound watery. Both channels share the same gains. Neutral levels return the input delayed by one analysis window.",
    ),
    Entry::extension(
        4,
        &super::texture_kalman::DESCRIPTOR.metadata,
        "texture_kalman",
        "Filter",
        "Separates sustained sound, attacks and texture using a Kalman estimate of the next complex spectrum.",
        "Start with all three levels at 0 dB. On a drum room or a plucked instrument, lower Texture by 3 dB to hear how this detector treats the wash. Attack uses the same detector in both versions. Lengthen Memory to average predictability over a longer interval.",
        "It predicts each bin from a complex state and updates its uncertainty after measuring the prediction error. A rise in stereo energy selects Attack. Predictability divides the rest between Body and Texture. Both channels receive the same gains on the original spectrum. Neutral levels return the input delayed by one analysis window.",
    ),
    Entry::extension(
        5,
        &super::spectral_ruin::DESCRIPTOR.metadata,
        "spectral_ruin",
        "Distortion",
        "Clips individual frequencies as the sound arrives. Sustained notes can recede while drum hits cut through.",
        "Turn down your monitors and loop a bass line with drums. Set Dry/Wet to 100%, leave Ruin at 0% and set Tune to 187.5 Hz. Push Drive all the way up for a dense crush. Sweep Tune slowly to hear individual harmonics fall away. Raise Ruin to fold the spectrum and change its phase, or blend back the original with Dry/Wet.",
        "Tune sets the spacing of the frequency bins. At 48 kHz, 187.5 Hz uses the current sample and the previous 255. Drive multiplies the input by up to 64 before clipping. Each bin takes its gain from the louder channel. The processor reconstructs only the current sample, so there is no lookahead or added delay.",
    ),
];
