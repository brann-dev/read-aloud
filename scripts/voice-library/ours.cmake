# Handed to audio.cpp's own build by scripts/build-voices.mjs (CMAKE_PROJECT_TOP_LEVEL_INCLUDES):
# compiles ours.cpp into its library, once that is there. No file of audio.cpp is changed.
set(READALOUD_OURS "${CMAKE_CURRENT_LIST_DIR}/ours.cpp")
cmake_language(DEFER DIRECTORY "${CMAKE_SOURCE_DIR}" CALL target_sources audiocpp PRIVATE "${READALOUD_OURS}")
