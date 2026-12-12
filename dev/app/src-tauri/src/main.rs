// 배포판 (release) 은 콘솔 창 없이 띄운다
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    sfm_rs_lib::run()
}
