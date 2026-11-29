package dev.cloister.app.cloister

import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** An invite opened before signing in waits for sign-in. */
class InviteHoldTest {
    private val token = "0123456789abcdef0123456789abcdef"
    private val hold = InviteHold(File(Files.createTempDirectory("hold").toFile(), "held-invite"))

    @Test
    fun anInviteLinkIsKeptUntilReleased() {
        assertNull(hold.held())
        assertNull(hold.hold("cloister://join/$token"))
        assertEquals(token, InviteHold(hold.file).held())
        hold.release()
        assertNull(hold.held())
    }

    @Test
    fun somethingThatIsntAnInviteIsNotKept() {
        assertEquals(Notice("That isn't an invite code. Paste the whole code or link you were sent."), hold.hold("cloister://join/nope"))
        assertNull(hold.held())
    }
}
