package dev.cloister.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Cat on each screen and naming it, as on the desktop (ADR 0006: no pose is negative). */
class CatTest {
    @Test
    fun eachScreenHasItsOwnPoseAndTheGardenTakesTheBackends() {
        val pumpkin = Cat("Pumpkin", CatPose.Away)
        assertEquals(CatArt.AsleepInCorner, CatView.of(CatScene.DeepSession, pumpkin).art)
        assertEquals(CatArt.Waking, CatView.of(CatScene.Ended, pumpkin).art)
        assertEquals(CatArt.CurledUp, CatView.of(CatScene.Ritual, pumpkin).art)
        assertEquals(CatArt.Away, CatView.of(CatScene.Garden, pumpkin).art)
        assertEquals(CatArt.AsleepInCorner, CatView.of(CatScene.Garden, Cat(null, CatPose.Deep)).art)
        assertEquals(CatArt.Asleep, CatView.of(CatScene.Garden, Cat(null, CatPose.Asleep)).art)
        assertEquals(CatArt.Idle, CatView.of(CatScene.Garden, Cat(null, CatPose.Idle)).art)
    }

    @Test
    fun aScreenReaderHearsWhatTheCatIsDoingAndAwayIsNeverWorse() {
        assertEquals("Pumpkin is asleep in the corner.", CatView.of(CatScene.DeepSession, Cat("Pumpkin", CatPose.Deep)).description)
        assertEquals("Your Cat wakes and comes over.", CatView.of(CatScene.Ended, Cat()).description)
        assertEquals("Your Cat curls up for the night.", CatView.of(CatScene.Ritual, Cat()).description)
        assertEquals("Pumpkin is out exploring.", CatView.of(CatScene.Garden, Cat("Pumpkin", CatPose.Away)).description)
        assertEquals("asleep_in_corner", CatArt.AsleepInCorner.key)
        assertTrue(CatArt.AsleepInCorner.breathing)
        assertTrue(CatArt.CurledUp.breathing)
        assertFalse(CatArt.Waking.breathing)
    }

    @Test
    fun namingTheCatIsOptionalAndAtMostFortyCharacters() {
        assertEquals(CatName.Valid("Pumpkin"), CatName.check("  Pumpkin "))
        assertEquals(CatName.Valid(null), CatName.check("   "))
        assertEquals(CatName.TooLong, CatName.check("x".repeat(41)))
        assertEquals("Your Cat is called Pumpkin.", CatName.recorded("Pumpkin"))
        assertEquals("Your Cat has no name for now.", CatName.recorded(null))
        assertEquals("A Cat's name is at most 40 characters.", CatName.TOO_LONG)
    }
}
