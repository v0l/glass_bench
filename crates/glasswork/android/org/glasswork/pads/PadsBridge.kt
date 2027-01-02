package org.glasswork.pads

import android.app.Activity
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import java.util.concurrent.ConcurrentLinkedQueue

class PadsBridge(private val activity: Activity) {
    private val queue = ConcurrentLinkedQueue<String>()
    private var view: InputView? = null

    fun attach() {
        if (view != null) return
        val input = InputView(activity, queue)
        input.isFocusableInTouchMode = true
        activity.addContentView(input, ViewGroup.LayoutParams(1, 1))
        input.requestFocus()
        view = input
    }

    fun poll(): String? = queue.poll()

    private class InputView(context: Activity, private val queue: ConcurrentLinkedQueue<String>) : View(context) {
        override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
            if (event.source and InputDevice.SOURCE_GAMEPAD == 0 && event.source and InputDevice.SOURCE_DPAD == 0) {
                return super.onKeyDown(keyCode, event)
            }
            queue.add("key,${event.deviceId},$keyCode,1")
            return true
        }

        override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
            if (event.source and InputDevice.SOURCE_GAMEPAD == 0 && event.source and InputDevice.SOURCE_DPAD == 0) {
                return super.onKeyUp(keyCode, event)
            }
            queue.add("key,${event.deviceId},$keyCode,0")
            return true
        }

        override fun onGenericMotionEvent(event: MotionEvent): Boolean {
            if (event.source and InputDevice.SOURCE_GAMEPAD == 0 && event.source and InputDevice.SOURCE_JOYSTICK == 0) {
                return super.onGenericMotionEvent(event)
            }
            for (axis in AXES) {
                val value = event.getAxisValue(axis)
                if (value != 0f || axis in HAT) {
                    queue.add("motion,${event.deviceId},$axis,$value")
                }
            }
            return true
        }

        private companion object {
            val AXES = intArrayOf(
                MotionEvent.AXIS_X, MotionEvent.AXIS_Y,
                MotionEvent.AXIS_Z, MotionEvent.AXIS_RZ,
                MotionEvent.AXIS_RX, MotionEvent.AXIS_RY,
                MotionEvent.AXIS_HAT_X, MotionEvent.AXIS_HAT_Y,
                MotionEvent.AXIS_LTRIGGER, MotionEvent.AXIS_RTRIGGER,
            )
            val HAT = setOf(MotionEvent.AXIS_HAT_X, MotionEvent.AXIS_HAT_Y)
        }
    }
}
