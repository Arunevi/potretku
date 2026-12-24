# Penghubung ke inti Rust dipanggil lewat JNA berdasarkan nama.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class site.potretku.core.** { *; }
-dontwarn java.awt.**
-dontwarn org.slf4j.**
