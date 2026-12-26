package org.glassbench.text

import android.app.Activity
import android.content.Context
import android.text.Editable
import android.text.Selection
import android.text.SpannableStringBuilder
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import java.util.concurrent.ConcurrentLinkedQueue

class TextBridge(private val activity: Activity) {
    private val updates = ConcurrentLinkedQueue<String>()
    private var view: InputView? = null

    fun poll(): String? = updates.poll()

    fun show(generation: Int, inputType: Int, imeOptions: Int, text: String, anchor: Int, caret: Int) {
        activity.runOnUiThread {
            val input = view ?: InputView(activity, updates).also {
                activity.addContentView(it, ViewGroup.LayoutParams(1, 1))
                view = it
            }
            input.inputType = inputType
            input.imeOptions = imeOptions
            input.replace(generation, text, anchor, caret)
            input.showing = true
            input.post {
                input.requestFocus()
                input.manager.restartInput(input)
                input.manager.showSoftInput(input, 0)
            }
        }
    }

    fun update(generation: Int, text: String, anchor: Int, caret: Int) {
        activity.runOnUiThread {
            val input = view ?: return@runOnUiThread
            input.replace(generation, text, anchor, caret)
            input.manager.restartInput(input)
        }
    }

    fun hide() {
        activity.runOnUiThread {
            val input = view ?: return@runOnUiThread
            input.showing = false
            input.manager.hideSoftInputFromWindow(input.windowToken, 0)
            input.clearFocus()
        }
    }
}

private class InputView(context: Context, private val updates: ConcurrentLinkedQueue<String>) : View(context) {
    val manager = context.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
    var inputType = 0
    var imeOptions = 0
    var showing = false
    private var generation = 0
    private var editable: Editable = SpannableStringBuilder()

    init {
        isFocusable = true
        isFocusableInTouchMode = true
    }

    fun replace(generation: Int, text: String, anchor: Int, caret: Int) {
        this.generation = generation
        editable = SpannableStringBuilder(text)
        Selection.setSelection(editable, anchor.coerceIn(0, text.length), caret.coerceIn(0, text.length))
    }

    override fun onCheckIsTextEditor() = true

    override fun onKeyPreIme(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_BACK && showing) {
            if (event.action == KeyEvent.ACTION_UP) updates.add("$generation 2\n")
            return true
        }
        return super.onKeyPreIme(keyCode, event)
    }

    override fun onCreateInputConnection(attrs: EditorInfo): InputConnection {
        attrs.inputType = inputType
        attrs.imeOptions = imeOptions
        attrs.initialSelStart = Selection.getSelectionStart(editable)
        attrs.initialSelEnd = Selection.getSelectionEnd(editable)
        return Connection(generation)
    }

    private inner class Connection(private val born: Int) : BaseInputConnection(this@InputView, true) {
        private var batch = 0

        private val stale = SpannableStringBuilder()

        override fun getEditable() = if (born == generation) this@InputView.editable else stale

        private fun changed(done: Boolean): Boolean {
            if (batch > 0 || born != generation) return done
            val text = editable.toString()
            val anchor = Selection.getSelectionStart(editable)
            val caret = Selection.getSelectionEnd(editable)
            val from = getComposingSpanStart(editable)
            val to = getComposingSpanEnd(editable)
            updates.add("$born 0 $anchor $caret $from $to\n$text")
            manager.updateSelection(this@InputView, anchor, caret, from, to)
            return done
        }

        private fun submit(): Boolean {
            if (born == generation) updates.add("$born 1\n")
            return true
        }

        override fun beginBatchEdit(): Boolean {
            batch++
            return true
        }

        override fun endBatchEdit(): Boolean {
            if (batch == 0) return false
            batch--
            changed(true)
            return batch > 0
        }

        override fun commitText(text: CharSequence, cursor: Int) =
            if (text.toString() == "\n") submit() else changed(super.commitText(text, cursor))

        override fun setComposingText(text: CharSequence, cursor: Int) =
            changed(super.setComposingText(text, cursor))

        override fun setComposingRegion(start: Int, end: Int) = changed(super.setComposingRegion(start, end))

        override fun finishComposingText() = changed(super.finishComposingText())

        override fun deleteSurroundingText(before: Int, after: Int) =
            changed(super.deleteSurroundingText(before, after))

        override fun deleteSurroundingTextInCodePoints(before: Int, after: Int) =
            changed(super.deleteSurroundingTextInCodePoints(before, after))

        override fun setSelection(start: Int, end: Int) = changed(super.setSelection(start, end))

        override fun performEditorAction(action: Int) = submit()

        override fun sendKeyEvent(event: KeyEvent): Boolean {
            if (event.action != KeyEvent.ACTION_DOWN) return true
            val typed = event.unicodeChar
            return when {
                event.keyCode == KeyEvent.KEYCODE_ENTER || event.keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER -> submit()
                event.keyCode == KeyEvent.KEYCODE_DEL -> backspace()
                typed != 0 -> commitText(String(Character.toChars(typed)), 1)
                else -> super.sendKeyEvent(event)
            }
        }

        private fun backspace(): Boolean {
            val anchor = Selection.getSelectionStart(editable)
            val caret = Selection.getSelectionEnd(editable)
            if (anchor == caret) return deleteSurroundingTextInCodePoints(1, 0)
            editable.delete(minOf(anchor, caret), maxOf(anchor, caret))
            return changed(true)
        }
    }
}
