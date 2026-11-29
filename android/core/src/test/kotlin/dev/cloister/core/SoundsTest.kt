package dev.cloister.core

import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Sound for celebrations (ADR 0006), as on the desktop. A fake output: tests never play sound. */
class SoundsTest {
    private class FakeOutput : SoundOutput {
        val played = mutableListOf<String>()
        override fun play(sound: Sound) {
            played += sound.id
        }
    }

    private class DeviceDir {
        val file: File = File(Files.createTempDirectory("sound").toFile(), "sound.json")
        fun open() = Sounds(file)
    }

    private fun celebration(kind: CelebrationKind) =
        Celebration(kind, emptyList(), null, Motion.Full, "", "", "")

    private val idle = Moment()

    @Test
    fun soundIsOnByDefaultAndACelebrationPlaysItsSound() {
        val sounds = DeviceDir().open()
        assertTrue(sounds.isOn)
        val output = FakeOutput()
        assertEquals(Sound.StoneSettles, sounds.play(celebration(CelebrationKind.DeepSessionEnded), idle, output))
        assertEquals(listOf("stone_settles"), output.played)
    }

    @Test
    fun eachCelebrationHasItsOwnPlaceholderSound() {
        val device = DeviceDir()
        val output = FakeOutput()
        for (kind in CelebrationKind.entries) device.open().play(celebration(kind), idle, output)
        assertEquals(listOf("stone_settles", "shutdown_bell", "look_back", "milestone_chime"), output.played)
        assertEquals(listOf("stone_settles", "shutdown_bell", "look_back", "milestone_chime"), Sound.entries.map { it.id })
    }

    @Test
    fun theSoundSwitchSilencesEveryCelebration() {
        val sounds = DeviceDir().open()
        sounds.setOn(false)
        assertFalse(sounds.isOn)
        val output = FakeOutput()
        for (kind in CelebrationKind.entries) assertNull(sounds.play(celebration(kind), idle, output))
        assertTrue(output.played.isEmpty())
        sounds.setOn(true)
        sounds.play(celebration(CelebrationKind.ShutdownComplete), idle, output)
        assertEquals(listOf("shutdown_bell"), output.played)
    }

    @Test
    fun theSoundSwitchIsKeptPerDevice() {
        val phone = DeviceDir()
        val tablet = DeviceDir()
        phone.open().setOn(false)
        assertFalse(phone.open().isOn)
        assertTrue(tablet.open().isOn)
    }

    @Test
    fun nothingSoundsWhileABlockIsRunning() {
        val output = FakeOutput()
        assertNull(DeviceDir().open().play(celebration(CelebrationKind.MilestoneReached), Moment(blockRunning = true), output))
        assertTrue(output.played.isEmpty())
    }

    @Test
    fun anUnreadableSettingFallsBackToSoundOn() {
        val device = DeviceDir()
        device.file.writeText("not json")
        assertTrue(device.open().isOn)
    }
}
