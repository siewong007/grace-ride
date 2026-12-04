package org.pjstatecm.graceride

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.pjstatecm.graceride.ui.screens.home.onboardingSignupCounts

class OnboardingSignupTest {
    @Test fun onlyActiveSignupsCount() {
        assertTrue(onboardingSignupCounts("going"))
        assertTrue(onboardingSignupCounts("waitlist"))
        assertFalse(onboardingSignupCounts("cancelled"))
        assertFalse(onboardingSignupCounts(null))
        assertFalse(onboardingSignupCounts(""))
    }
}
