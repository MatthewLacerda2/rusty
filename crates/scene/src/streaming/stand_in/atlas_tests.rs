use super::tests::{atlas, corners, put, refused, stand_in, with};
use super::*;
use crate::lighting::settings::MAX_PAGE;

#[test]
fn a_stand_in_that_glows_nowhere_stores_one_page() {
    let dark = with(atlas(16, 3, false));
    let bytes = file::encode(&dark);
    assert_eq!(file::decode(&bytes).expect("whole"), dark);
    let page = dark.atlas().gpu_bytes();
    assert_eq!(page, 256 + 64 + 16);
    assert_eq!(file::encode(&stand_in()).len(), bytes.len() + page);
}

/// Of the length its header asks for, so the count alone is wrong.
#[test]
fn a_file_of_no_page_or_of_three_is_refused() {
    let dark = with(atlas(16, 3, false));
    let whole = file::encode(&dark);
    let page = dark.atlas().gpu_bytes();
    let mut none = whole[..whole.len() - page].to_vec();
    put(&mut none, 6, 0);
    let mut three = [whole.as_slice(), &vec![0; 2 * page]].concat();
    put(&mut three, 6, 3);
    assert!(refused(&none).contains("0 atlas pages"));
    assert!(refused(&three).contains("3 atlas pages"));
}

#[test]
fn an_atlas_that_could_not_be_uploaded_is_refused_naming_why() {
    let refused = |a: Atlas| StandIn::new(corners(), vec![0, 1, 2], a).unwrap_err();
    assert!(refused(atlas(16, 0, false)).contains("0 levels"));
    assert!(refused(atlas(16, 4, false)).contains("4 levels"));
    assert!(refused(atlas(6, 1, false)).contains("6² atlas"));
    let empty_huge = Atlas {
        edge: MAX_PAGE * 2,
        ..atlas(4, 1, false)
    };
    assert!(refused(empty_huge).contains("up to"));
    let mut short = atlas(16, 2, true);
    short.base[1].pop();
    assert!(refused(short).contains("base colour level 1"));
    let edit = |edit: fn(&mut Vec<Vec<u8>>)| {
        let mut a = atlas(16, 2, true);
        edit(a.emission.as_mut().expect("glows"));
        refused(a)
    };
    assert!(edit(|e| e[0].truncate(9)).contains("emission level 0"));
    assert!(edit(|e| e.truncate(1)).contains("1 emission levels beside 2"));
}
