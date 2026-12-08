cmake_minimum_required(VERSION 3.20)
project(fart_field_cabi LANGUAGES C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

add_library(fart_field_cabi_ref STATIC fart_field_cabi_ref.c)
target_include_directories(fart_field_cabi_ref PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/../../include)
if(UNIX)
    target_link_libraries(fart_field_cabi_ref PRIVATE m)
endif()
