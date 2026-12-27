package com.marcusrosado.anibeam.core

/** The Rust half (`rust/src/jni.rs`). Everything but [Core] stays away from it. */
internal object Native {
    init {
        System.loadLibrary("anibeam")
    }

    /** Hears the core's events, as JSON, on the core's own thread. */
    interface Sink {
        fun say(line: ByteArray)
    }

    /** Null when the core opened, else why it did not. Blocks. */
    @JvmStatic external fun open(dir: String): String?

    /** One ask, its first byte 1 for an answer and 0 for a refusal, the rest JSON. Blocks. */
    @JvmStatic external fun ask(name: String, body: ByteArray): ByteArray

    @JvmStatic external fun listen(sink: Sink)

    /** Speaks a language and says which it took. */
    @JvmStatic external fun speak(locale: String): String

    /** A line of the catalog: [args] is name, value, name, value; [numbers] a bit per number. */
    @JvmStatic external fun word(id: String, args: Array<String>, numbers: Int): String
}
