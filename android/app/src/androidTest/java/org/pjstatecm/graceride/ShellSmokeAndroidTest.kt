package org.pjstatecm.graceride

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.pjstatecm.graceride.data.session.InMemoryStore
import org.pjstatecm.graceride.di.AppContainer
import org.pjstatecm.graceride.ui.screens.login.LoginScreen
import org.pjstatecm.graceride.ui.theme.GraceRideTheme

@RunWith(AndroidJUnit4::class)
class ShellSmokeAndroidTest {

    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun loginScreenRendersPasskeyButtonForReleaseSmoke() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val container = AppContainer(ctx, InMemoryStore())
        val expectedText = ctx.getString(R.string.login_passkey)
        composeRule.setContent {
            GraceRideTheme(darkTheme = false) {
                LoginScreen(container = container)
            }
        }
        composeRule.onNodeWithText(expectedText).assertIsDisplayed()
    }
}
