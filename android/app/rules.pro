# The bridge to the core is found by name, from the other side
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class io.kyrenaios.triveni.core.** { *; }
-dontwarn java.awt.**
