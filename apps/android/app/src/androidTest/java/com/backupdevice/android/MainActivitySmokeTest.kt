package com.backupdevice.android

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class MainActivitySmokeTest {

    @get:Rule
    val composeRule = createAndroidComposeRule<MainActivity>()

    @Test
    fun appLaunchesAndNavigatesToSettings() {
        composeRule.onNodeWithText("Choose what this device should protect").assertIsDisplayed()
        composeRule.onNodeWithTag("destination-settings").assertIsDisplayed().performClick()
        composeRule.onNodeWithText("Idle policy").assertIsDisplayed()
        composeRule.onNodeWithText("Schedule backup now").performScrollTo().assertIsDisplayed()
    }
}
