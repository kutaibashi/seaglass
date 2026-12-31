# Fetches what understands speech into third-party/voices, 70 MB. Building does
# it by itself. Alone, as for the tests of the core:
#
#   cmake -P tools/get-voices.cmake
#
# The files are those of TinyASR, at the same state as third-party/tinyasr.

set(voices "${CMAKE_CURRENT_LIST_DIR}/../third-party/voices")
cmake_path(NORMAL_PATH voices)
set(place "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models")

function(get_voice name theirs sum)
  set(file "${voices}/${name}")
  set(voice_files ${voice_files} "${file}" PARENT_SCOPE)
  if(EXISTS "${file}")
    file(SHA256 "${file}" found)
    if(found STREQUAL sum)
      return()
    endif()
  endif()
  message(STATUS "Fetching ${name}")
  foreach(try 1 2 3)
    file(DOWNLOAD "${place}/${theirs}" "${file}.part" STATUS status TLS_VERIFY ON INACTIVITY_TIMEOUT 60)
    list(GET status 0 fault)
    if(fault EQUAL 0)
      file(SHA256 "${file}.part" found)
      if(found STREQUAL sum)
        file(RENAME "${file}.part" "${file}")
        return()
      endif()
      set(status "it is not the file that was expected")
    endif()
  endforeach()
  file(REMOVE "${file}.part")
  message(FATAL_ERROR "${name} can't be fetched: ${status}")
endfunction()

get_voice(english.tzf.gz en-ru-uk.tzf.gz 5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53)
get_voice(arabic.tzf.gz ar.tzf.gz 5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4)
get_voice(tongues.bin.gz tinylid.bin.gz 3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79)
get_voice(pauses.onnx.gz silero_vad.onnx.gz 4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13)
