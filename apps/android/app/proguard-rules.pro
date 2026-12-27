# Rust calls these by name over JNI
-keep class com.marcusrosado.anibeam.core.Native { *; }
-keep interface com.marcusrosado.anibeam.core.Native$Sink { *; }
-keep class com.marcusrosado.anibeam.player.PlayerNative { *; }
-keep interface com.marcusrosado.anibeam.player.PlayerNative$Sink { *; }

# Room, WorkManager and Glance make these by name through their empty constructor. Their own rules
# keep the classes only, and R8 then drops the constructors: the app would not start.
-keep class * extends androidx.room.RoomDatabase { <init>(); }
-keep class * extends androidx.work.InputMerger { <init>(); }
-keep class * extends androidx.glance.appwidget.action.ActionCallback { <init>(); }
