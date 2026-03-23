cmake_minimum_required (VERSION 3.5)
project (vsbExtract)

set(CMAKE_MODULE_PATH ${CMAKE_CURRENT_SOURCE_DIR}/CMakeModules)
set(CPACK_PACKAGE_VERSION_MAJOR 1)
set(CPACK_PACKAGE_VERSION_MINOR 0)
set(CPACK_PACKAGE_VERSION_PATCH 1)

set(target_dir "bin")

# set default flags values for all projects
# set(CMAKE_C_FLAGS "${CMAKE_C_FLAGS}")
# set(CMAKE_C_FLAGS_RELEASE "-w -Os -fomit-frame-pointer ${CMAKE_C_FLAGS_RELEASE}")
# set(CMAKE_C_FLAGS_DEBUG "-Wall -O0 -g -DDEBUG ${CMAKE_C_FLAGS_DEBUG}")
set(CMAKE_CXX_FLAGS "${CMAKE_C_FLAGS} -std=c++11 -fpermissive")
# set(CMAKE_CXX_FLAGS_RELEASE ${CMAKE_C_FLAGS_RELEASE})
# set(CMAKE_CXX_FLAGS_DEBUG ${CMAKE_C_FLAGS_DEBUG})
# set(CMAKE_CXX_COMPILER "gcc")
set(CMAKE_C_FLAGS "${CMAKE_C_FLAGS} -g -D__LIBAVRESAMPLE__ -std=c99")

add_library(vsb-io STATIC
	./src/VSBIODLL.cpp
	./src/StandardLibrary/src/OFile.cpp
	./src/VSBIO/src/VSBIO.cpp
	./src/VSBIO/src/MessageTimeDecoderVSB.cpp
)
	

if (UNIX)
	add_definitions(-DLINUXSO)
else(UNIX)
	add_definitions()
endif(UNIX)


include_directories(
	./src/VSBIO/include
	./src/StandardLibrary/include
)

install (TARGETS vsb-io  DESTINATION .)

# target_link_libraries(vsb-io " -lz -ldl -pthread -static-libstdc++")