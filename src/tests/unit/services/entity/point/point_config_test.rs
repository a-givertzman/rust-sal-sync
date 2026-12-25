#[cfg(test)]

mod point_config {
    use std::{sync::Once, time::Duration};
    use debugging::session::{DebugSession, LogLevel};
    use log::debug;
    use serde_json::json;
    use testing::stuff::max_test_duration::TestDuration;
    use crate::services::{conf::{ConfDuration, ConfDurationUnit}, entity::{Name, PointConf, PointConfAddress, PointConfFilter, PointConfHistory, PointType}};
    ///
    ///
    static INIT: Once = Once::new();
    ///
    /// once called initialisation
    fn init_once() {
        INIT.call_once(|| {
            // implement your initialisation code to be called only once for current test file
        })
    }
    ///
    /// returns:
    ///  - ...
    fn init_each() -> () {}
    ///
    ///
    #[test]
    fn serialize() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        println!();
        let self_id = "test PointConf deserialize";
        println!("\n{}", self_id);
        let test_duration = TestDuration::new(self_id, Duration::from_secs(1));
        test_duration.run().unwrap();
        let test_data = [
            (r#"
                    Point.Name.0:
                        type: Bool      # Bool / Int / Real / String / Json
                        alarm: 0        # 0..15
                        address:
                            offset: 0   # 0..65535
                            bit: 0      # 0..255
                        filters:
                            threshold: 5.0    # 5 threshold
                        comment: Test Point Bool"#,
                PointConf {
                    id: 0,
                    name: format!("Point.Name.0"),
                    type_: PointType::Bool,
                    history: PointConfHistory::None, alarm: Some(0),
                    address: Some(PointConfAddress { offset: Some(0), bit: Some(0) }),
                    filters: Some(PointConfFilter { threshold: 5.0, factor: None, tau: None }),
                    comment: Some(format!("Test Point Bool")),
                },
            ),
            (r#"
                    Point.Name.0:
                        type: Bool      # Bool / Int / Real / String / Json
                        alarm: 0        # 0..15
                        address:
                            offset: 0   # 0..65535
                            bit: 0      # 0..255
                        filters:
                            threshold: 5.0    # 5 threshold
                            factor: 0.1
                        comment: Test Point Bool"#,
                PointConf {
                    id: 0,
                    name: format!("Point.Name.0"),
                    type_: PointType::Bool,
                    history: PointConfHistory::None, alarm: Some(0),
                    address: Some(PointConfAddress { offset: Some(0), bit: Some(0) }),
                    filters: Some(PointConfFilter { threshold: 5.0, factor: Some(0.1), tau: None }),
                    comment: Some(format!("Test Point Bool")),
                },
            ),
            (r#"
                    PointName1:
                        type: Int       # Bool / Int / Real / String / Json
                        history: r      # ommit - None / r - Read / w - Write / rw - ReadWrite
                        address:
                            offset: 0   # 0..65535
                        comment: Test Point"#,
                PointConf {
                    id: 0,
                    name: format!("PointName1"),
                    type_: PointType::Int,
                    history: PointConfHistory::Read, alarm: None,
                    address: Some(PointConfAddress { offset: Some(0), bit: None }),
                    filters: None,
                    comment: Some(format!("Test Point")),
                },
            ),
            (r#"
                    PointName2:
                        type: Int       # Bool / Int / Real / String / Json
                        alarm: 4        # 0..15
                        address:
                            offset: 0   # 0..65535
                        comment: Test Point"#,
                PointConf {
                    id: 0,
                    name: format!("PointName2"),
                    type_: PointType::Int,
                    history: PointConfHistory::None, alarm: Some(4),
                    address: Some(PointConfAddress { offset: Some(0), bit: None }),
                    filters: None,
                    comment: Some(format!("Test Point")),
                },
            ),
            (r#"
                    PointName3:
                        type: Int       # Bool / Int / Real / String / Json
                        history: w      # ommit - None / r - Read / w - Write / rw - ReadWrite
                        address:
                            offset: 12   # 0..65535
                        comment: Test Point"#,
                PointConf {
                    id: 0,
                    name: format!("PointName3"),
                    type_: PointType::Int,
                    history: PointConfHistory::Write, alarm: None,
                    address: Some(PointConfAddress { offset: Some(12), bit: None }),
                    filters: None,
                    comment: Some(format!("Test Point")),
                },
            ),
            (r#"
                    PointName4:
                        type: Int       # Bool / Int / Real / String / Json
                        history: rw     # ommit - None / r - Read / w - Write / rw - ReadWrite
                        address:
                            offset: 12   # 0..65535
                        comment: Test Point"#,
                PointConf {
                    id: 0,
                    name: format!("PointName4"),
                    type_: PointType::Int,
                    history: PointConfHistory::ReadWrite, alarm: None,
                    address: Some(PointConfAddress { offset: Some(12), bit: None }),
                    filters: None,
                    comment: Some(format!("Test Point")),
                },
            ),
            (r#"
                    Point.Name.Tau:
                        type: Real
                        filters:
                            threshold: 5.0
                            tau: 500 ms"#,
                PointConf {
                    id: 0,
                    name: format!("Point.Name.Tau"),
                    type_: PointType::Real,
                    history: PointConfHistory::None, alarm: None,
                    address: None,
                    filters: Some(PointConfFilter {
                        threshold: 5.0, factor: None,
                        tau: Some(ConfDuration::new(500, ConfDurationUnit::Millis)),
                    }),
                    comment: None,
                },
            ),
        ];
        for (target, conf) in test_data {
            let target: serde_yaml::Value = serde_yaml::from_str(target).unwrap();
            let result = conf.to_yaml();
            debug!("{} | Serialized PointConf: {:?}", self_id, json!(result).to_string());
            // println!("{:?}", json!(result).to_string());
            assert!(result == target, "\nresult: {:?}\ntarget: {:?}", result, target);
        }
        test_duration.exit();
    }
    ///
    ///
    #[test]
    fn deserialize_yaml() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        println!();
        let self_id = "deserialize_yaml";
        let self_name = Name::new("", self_id);
        println!("\n{}", self_id);
        let test_duration = TestDuration::new(self_id, Duration::from_secs(10));
        test_duration.run().unwrap();
        let test_data = [
            (r#"
                    PointName0:
                        type: bool      # Bool / Int / Real / String / Json
                        history: rw      # None / Read / Write
                        alarm: 0        # 0..15
                        address:
                            offset: 0   # 0..65535
                            bit: 0      # 0..255
                        filters:
                            threshold: 5    # 5% threshold
                        comment: Test Point Bool"#,
                PointConf {
                    id: 0,
                    name: format!("/{}/PointName0", self_id),
                    type_: PointType::Bool,
                    history: PointConfHistory::ReadWrite, alarm: Some(0),
                    address: Some(PointConfAddress { offset: Some(0), bit: Some(0) }),
                    filters: Some(PointConfFilter { threshold: 5.0, factor: None, tau: None }),
                    comment: Some(format!("Test Point Bool")),
                },
            ),
            (r#"
                    PointName1:
                        type: Int       # Bool / Int / Real / String / Json
                        history: w      # None / Read / Write
                        address:
                            offset: 0   # 0..65535
                        comment: Test Point"#,
                PointConf {
                    id: 0,
                    name: format!("/{}/PointName1", self_id),
                    type_: PointType::Int,
                    history: PointConfHistory::Write, alarm: None,
                    address: Some(PointConfAddress { offset: Some(0), bit: None }),
                    filters: None,
                    comment: Some(format!("Test Point")),
                },
            ),
            (r#"
                    PointName2:
                        type: Int       # Bool / Int / Real / String / Json
                        alarm: 4        # 0..15
                        address:
                            offset: 0   # 0..65535
                        comment: Test Point"#,
                PointConf {
                    id: 0,
                    name: format!("/{}/PointName2", self_id),
                    type_: PointType::Int,
                    history: PointConfHistory::None, alarm: Some(4),
                    address: Some(PointConfAddress { offset: Some(0), bit: None }),
                    filters: None,
                    comment: Some(format!("Test Point")),
                },
            ),
            (r#"
                    PointName3:
                        type: Int       # Bool / Int / Real / String / Json
                        address:
                            offset: 12   # 0..65535
                        comment: Test Point"#,
                PointConf {
                    id: 0,
                    name: format!("/{}/PointName3", self_id),
                    type_: PointType::Int,
                    history: PointConfHistory::None, alarm: None,
                    address: Some(PointConfAddress { offset: Some(12), bit: None }),
                    filters: None,
                    comment: Some(format!("Test Point")),
                },
            ),
            (r#"
                    Point.Name.Tau:
                        type: Real
                        filters:
                            threshold: 5.0
                            tau: 500 ms"#,
                PointConf {
                    id: 0,
                    name: format!("/{self_id}/Point.Name.Tau"),
                    type_: PointType::Real,
                    history: PointConfHistory::None, alarm: None,
                    address: None,
                    filters: Some(PointConfFilter {
                        threshold: 5.0, factor: None,
                        tau: Some(ConfDuration::new(500, ConfDurationUnit::Millis)),
                    }),
                    comment: None,
                },
            ),
        ];
        for (conf, target) in test_data {
            let conf = serde_yaml::from_str(conf).unwrap();
            let result = PointConf::from_yaml(&self_name, &conf);
            assert!(result == target, "\nresult: {:?}\ntarget: {:?}", result, target);
        }
        test_duration.exit();
    }
    ///
    ///
    #[test]
    fn deserialize_json() {
        DebugSession::new().filter(LogLevel::Debug).init().unwrap();
        init_once();
        init_each();
        println!();
        let self_id = "deserialize_json";
        println!("\n{}", self_id);
        let test_duration = TestDuration::new(self_id, Duration::from_secs(10));
        test_duration.run().unwrap();
        let test_data = [
            (&format!(r#"{{
                "name": "/{}/PointName0",
                "type": "bool",
                "history": "rw",
                "alarm": 0,
                "address": {{
                    "offset": 0,
                    "bit": 0
                }},
                "filters": {{
                    "threshold": 5
                }},
                "comment": "Test Point Bool"}}"#, self_id),
                PointConf {
                    id: 0,
                    name: format!("/{}/PointName0", self_id),
                    type_: PointType::Bool,
                    history: PointConfHistory::ReadWrite, alarm: Some(0),
                    address: Some(PointConfAddress { offset: Some(0), bit: Some(0) }),
                    filters: Some(PointConfFilter { threshold: 5.0, factor: None, tau: None }),
                    comment: Some(format!("Test Point Bool")),
                },
            ),
            // (r#"
            //         PointName1:
            //             type: Int       # Bool / Int / Real / String / Json
            //             history: w      # None / Read / Write
            //             address:
            //                 offset: 0   # 0..65535
            //             comment: Test Point"#,
            //     PointConf {
            //         name: format!("/{}/PointName1", self_id),
            //         _type: PointType::Int,
            //         history: PointConfHistory::Write, alarm: None,
            //         address: Some(PointConfAddress { offset: Some(0), bit: None }),
            //         filters: None,
            //         comment: Some(format!("Test Point")),
            //     },
            // ),
            // (r#"
            //         PointName2:
            //             type: Int       # Bool / Int / Real / String / Json
            //             alarm: 4        # 0..15
            //             address:
            //                 offset: 0   # 0..65535
            //             comment: Test Point"#,
            //     PointConf {
            //         name: format!("/{}/PointName2", self_id),
            //         _type: PointType::Int,
            //         history: PointConfHistory::None, alarm: Some(4),
            //         address: Some(PointConfAddress { offset: Some(0), bit: None }),
            //         filters: None,
            //         comment: Some(format!("Test Point")),
            //     },
            // ),
            // (r#"
            //         PointName3:
            //             type: Int       # Bool / Int / Real / String / Json
            //             address:
            //                 offset: 12   # 0..65535
            //             comment: Test Point"#,
            //     PointConf {
            //         name: format!("/{}/PointName3", self_id),
            //         _type: PointType::Int,
            //         history: PointConfHistory::None, alarm: None,
            //         address: Some(PointConfAddress { offset: Some(12), bit: None }),
            //         filters: None,
            //         comment: Some(format!("Test Point")),
            //     },
            // ),
        ];
        for (conf, target) in test_data {
            let conf = serde_json::from_str(conf).unwrap();
            // println!("conf: {:#?}", conf);
            let result = PointConf::from_json(&target.name, &conf).unwrap();
            assert!(result == target, "\nresult: {:?}\ntarget: {:?}", result, target);
        }
        test_duration.exit();
    }
}
