//Maya ASCII 2024 scene
//Name: .a_leg_with_controls.ma.tmp
//Codeset: UTF-8
requires maya "2024";
requires "mtoa" "1.0";
currentUnit -l centimeter -a degree -t film;
fileInfo "application" "aztek";
fileInfo "version" "1.0.0";
createNode transform -s -n "persp";
	setAttr ".v" no;
	setAttr ".t" -type "double3" 28 21 28 ;
	setAttr ".r" -type "double3" -27.93835272960238 45 0 ;
createNode camera -s -n "perspShape" -p "persp";
	setAttr ".coi" 44.82186966202994;
	setAttr ".imn" -type "string" "persp";
	setAttr ".den" -type "string" "persp_depth";
	setAttr ".man" -type "string" "persp_mask";
	setAttr ".hc" -type "string" "viewSet -p %camera";
createNode transform -s -n "top";
	setAttr ".v" no;
	setAttr ".t" -type "double3" 0 1000.1 0 ;
	setAttr ".r" -type "double3" -90 0 0 ;
createNode camera -s -n "topShape" -p "top";
	setAttr ".coi" 1000.1;
	setAttr ".o" yes;
	setAttr ".rnd" no;
	setAttr ".imn" -type "string" "top";
	setAttr ".den" -type "string" "top_depth";
	setAttr ".man" -type "string" "top_mask";
	setAttr ".hc" -type "string" "viewSet -t %camera";
createNode transform -s -n "front";
	setAttr ".v" no;
	setAttr ".t" -type "double3" 0 0 1000.1 ;
createNode camera -s -n "frontShape" -p "front";
	setAttr ".coi" 1000.1;
	setAttr ".o" yes;
	setAttr ".rnd" no;
	setAttr ".imn" -type "string" "front";
	setAttr ".den" -type "string" "front_depth";
	setAttr ".man" -type "string" "front_mask";
	setAttr ".hc" -type "string" "viewSet -f %camera";
createNode transform -s -n "side";
	setAttr ".v" no;
	setAttr ".t" -type "double3" 1000.1 0 0 ;
	setAttr ".r" -type "double3" 0 90 0 ;
createNode camera -s -n "sideShape" -p "side";
	setAttr ".coi" 1000.1;
	setAttr ".o" yes;
	setAttr ".rnd" no;
	setAttr ".imn" -type "string" "side";
	setAttr ".den" -type "string" "side_depth";
	setAttr ".man" -type "string" "side_mask";
	setAttr ".hc" -type "string" "viewSet -s %camera";
createNode joint -n "hip";
	setAttr ".t" -type "double3" 0 6 0 ;
	setAttr ".r" -type "double3" 0 0 0 ;
createNode joint -n "knee" -p "hip";
	setAttr ".t" -type "double3" 0 -3 0.4 ;
	setAttr ".r" -type "double3" 0 0 0 ;
createNode joint -n "ankle" -p "knee";
	setAttr ".t" -type "double3" 0 -3 -0.4 ;
createNode transform -n "footCtl";
createNode nurbsCurve -n "footCtlShape" -p "footCtl";
	setAttr -k off ".v";
	setAttr ".cc" -type "nurbsCurve" 
		3 8 2 no 3
		13 -2 -1 0 1 2 3 4 5 6 7 8 9 10
		11
		0.9403339498694692 0 -0.9403339498694689
		0.00000000000000008142878787733095 0 -1.3298330250652652
		-0.9403339498694689 0 -0.9403339498694692
		-1.3298330250652652 0 -0.0000000000000001628575757546619
		-0.9403339498694693 0 0.9403339498694689
		-0.00000000000000024428636363199285 0 1.3298330250652652
		0.9403339498694688 0 0.9403339498694693
		1.3298330250652652 0 0.0000000000000003257151515093238
		0.9403339498694692 0 -0.9403339498694689
		0.00000000000000008142878787733095 0 -1.3298330250652652
		-0.9403339498694689 0 -0.9403339498694692
		;
createNode transform -n "hipCtl";
	setAttr ".t" -type "double3" 0 6 0 ;
createNode nurbsCurve -n "hipCtlShape" -p "hipCtl";
	setAttr -k off ".v";
	setAttr ".cc" -type "nurbsCurve" 
		3 8 2 no 3
		13 -2 -1 0 1 2 3 4 5 6 7 8 9 10
		11
		1.2537785998259592 0 -1.253778599825959
		0.00000000000000010857171716977462 0 -1.7731107000870208
		-1.253778599825959 0 -1.2537785998259592
		-1.7731107000870208 0 -0.00000000000000021714343433954924
		-1.2537785998259594 0 1.253778599825959
		-0.00000000000000032571515150932385 0 1.7731107000870208
		1.2537785998259587 0 1.2537785998259594
		1.7731107000870208 0 0.0000000000000004342868686790985
		1.2537785998259592 0 -1.253778599825959
		0.00000000000000010857171716977462 0 -1.7731107000870208
		-1.253778599825959 0 -1.2537785998259592
		;
createNode ikHandle -n "legIk";
	setAttr ".pv" -type "double3" 0 -3 4 ;
	setAttr ".roc" yes;
createNode transform -n "kneeAim";
	setAttr ".t" -type "double3" 0 3 4 ;
createNode locator -n "kneeAimShape" -p "kneeAim";
	setAttr -k off ".v";
createNode lightLinker -s -n "lightLinker1";
createNode displayLayerManager -n "layerManager";
createNode displayLayer -n "defaultLayer";
	setAttr ".ufem" -type "stringArray" 0  ;
createNode renderLayerManager -n "renderLayerManager";
createNode renderLayer -n "defaultRenderLayer";
	setAttr ".g" yes;
createNode makeNurbCircle -n "makeNurbCircle1";
	setAttr ".normal" -type "double3" 0 1 0 ;
	setAttr ".radius" 1.2;
createNode makeNurbCircle -n "makeNurbCircle2";
	setAttr ".normal" -type "double3" 0 1 0 ;
	setAttr ".radius" 1.6;
createNode animCurveTL -n "footCtl_translateY";
	setAttr ".tan" 18;
	setAttr ".wgt" no;
	setAttr -s 3 ".ktv[0:2]"  1 0 12 2 24 0;
createNode animCurveTL -n "footCtl_translateZ";
	setAttr ".tan" 18;
	setAttr ".wgt" no;
	setAttr -s 2 ".ktv[0:1]"  1 0 24 3;
createNode ikEffector -n "effector1" -p "knee";
	setAttr ".v" no;
	setAttr ".t" -type "double3" 0 -3 -0.4 ;
	setAttr ".hd" yes;
createNode ikRPsolver -n "ikRPsolver";
createNode pointConstraint -n "legIk_pointConstraint1" -p "legIk";
	setAttr -s 1 ".tg";
	addAttr -dcb 0 -ci true -k true -sn "w0" -ln "footCtlW0" -dv 1 -min 0 -at "double";
	setAttr ".rst" -type "double3" 0 0 0 ;
	setAttr ".rsrr" -type "double3" 0 0 0 ;
	setAttr ".erp" yes;
createNode pointConstraint -n "hip_pointConstraint1" -p "hip";
	setAttr -s 1 ".tg";
	addAttr -dcb 0 -ci true -k true -sn "w0" -ln "hipCtlW0" -dv 1 -min 0 -at "double";
	setAttr ".rst" -type "double3" 0 6 0 ;
	setAttr ".rsrr" -type "double3" 0 0 0 ;
	setAttr ".erp" yes;
createNode poleVectorConstraint -n "legIk_poleVectorConstraint1" -p "legIk";
	setAttr -s 1 ".tg";
	addAttr -dcb 0 -ci true -k true -sn "w0" -ln "kneeAimW0" -dv 1 -min 0 -at "double";
	setAttr ".rst" -type "double3" 0 0 1 ;
	setAttr ".rsrr" -type "double3" 0 0 0 ;
	setAttr ".erp" yes;
createNode aiOptions -s -n "defaultArnoldRenderOptions";
createNode aiAOVFilter -s -n "defaultArnoldFilter";
createNode aiAOVDriver -s -n "defaultArnoldDriver";
createNode aiAOVDriver -s -n "defaultArnoldDisplayDriver";
createNode haroldBakeSettings -s -n "haroldBakeSettings";
createNode script -n "sceneConfigurationScriptNode";
	setAttr ".b" -type "string" "playbackOptions -min 1 -max 24 -ast 1 -aet 200 ";
	setAttr ".st" 6;
select -ne :time1;
	setAttr ".o" 1;
	setAttr ".unw" 1;
select -ne :hardwareRenderingGlobals;
	setAttr ".fprt" yes;
	setAttr ".rtfm" 1;
	setAttr ".otfna" -type "stringArray" 22 "NURBS Curves" "NURBS Surfaces" "Polygons" "Subdiv Surface" "Particles" "Particle Instance" "Fluids" "Strokes" "Image Planes" "UI" "Lights" "Cameras" "Locators" "Joints" "IK Handles" "Deformers" "Motion Trails" "Components" "Hair Systems" "Follicles" "Misc. UI" "Ornaments";
	setAttr ".otfva" -type "Int32Array" 22 0 1 1 1 1 1 1 1 1 0 0 0 0 0 0 0 0 0 0 0 0 0;
select -ne :renderPartition;
	setAttr -s 2 ".st";
select -ne :renderGlobalsList1;
select -ne :defaultShaderList1;
	setAttr -s 6 ".s";
select -ne :postProcessList1;
	setAttr -s 2 ".p";
select -ne :defaultRenderingList1;
select -ne :standardSurface1;
	setAttr ".bc" -type "float3" 0.4 0.4 0.4 ;
	setAttr ".sr" 0.5;
select -ne :openPBR_shader1;
	setAttr ".bc" -type "float3" 0.4 0.4 0.4 ;
	setAttr ".sr" 0.5;
select -ne :initialShadingGroup;
	setAttr ".ro" yes;
select -ne :initialParticleSE;
	setAttr ".ro" yes;
select -ne :defaultRenderGlobals;
select -ne :defaultResolution;
select -ne :defaultColorMgtGlobals;
	setAttr ".cfe" yes;
	setAttr ".cfp" -type "string" "<MAYA_RESOURCES>/OCIO-configs/Maya2022-default/config.ocio";
	setAttr ".dn" -type "string" "sRGB";
	setAttr ".otn" -type "string" "ACES 1.0 SDR-video (sRGB)";
	setAttr ".potn" -type "string" "ACES 1.0 SDR-video (sRGB)";
	setAttr ".vn" -type "string" "ACES 1.0 SDR-video";
	setAttr ".vtn" -type "string" "ACES 1.0 SDR-video (sRGB)";
	setAttr ".wsn" -type "string" "ACEScg";
select -ne :hardwareRenderGlobals;
	setAttr ".ctrs" 256;
	setAttr ".btrs" 512;
relationship "link" ":lightLinker1" ":initialShadingGroup.message" ":defaultLightSet.message";
relationship "link" ":lightLinker1" ":initialParticleSE.message" ":defaultLightSet.message";
relationship "shadowLink" ":lightLinker1" ":initialShadingGroup.message" ":defaultLightSet.message";
relationship "shadowLink" ":lightLinker1" ":initialParticleSE.message" ":defaultLightSet.message";
connectAttr "ankle.jo" "knee|effector1.jo";
connectAttr "ankle.ro" "knee|effector1.ro";
connectAttr "ankle.tx" "knee|effector1.tx";
connectAttr "ankle.ty" "knee|effector1.ty";
connectAttr "ankle.tz" "knee|effector1.tz";
connectAttr "footCtl.pm" "legIk|legIk_pointConstraint1.tg[0].tpm";
connectAttr "footCtl.rp" "legIk|legIk_pointConstraint1.tg[0].trp";
connectAttr "footCtl.rpt" "legIk|legIk_pointConstraint1.tg[0].trt";
connectAttr "footCtl.t" "legIk|legIk_pointConstraint1.tg[0].tt";
connectAttr "footCtl_translateY.o" "footCtl.ty";
connectAttr "footCtl_translateZ.o" "footCtl.tz";
connectAttr "hip.msg" "legIk.hsj";
connectAttr "hip.pim" "hip|hip_pointConstraint1.cpim";
connectAttr "hip.ro" "hip|hip_pointConstraint1.cro";
connectAttr "hip.rp" "hip|hip_pointConstraint1.crp";
connectAttr "hip.rpt" "hip|hip_pointConstraint1.crt";
connectAttr "hip.s" "knee.is";
connectAttr "hipCtl.pm" "hip|hip_pointConstraint1.tg[0].tpm";
connectAttr "hipCtl.rp" "hip|hip_pointConstraint1.tg[0].trp";
connectAttr "hipCtl.rpt" "hip|hip_pointConstraint1.tg[0].trt";
connectAttr "hipCtl.t" "hip|hip_pointConstraint1.tg[0].tt";
connectAttr "hip|hip_pointConstraint1.ctx" "hip.tx";
connectAttr "hip|hip_pointConstraint1.cty" "hip.ty";
connectAttr "hip|hip_pointConstraint1.ctz" "hip.tz";
connectAttr "hip|hip_pointConstraint1.w0" "hip|hip_pointConstraint1.tg[0].tw";
connectAttr "ikRPsolver.msg" "legIk.hsv";
connectAttr "knee.s" "ankle.is";
connectAttr "knee.s" "knee|effector1.is";
connectAttr "kneeAim.pm" "legIk|legIk_poleVectorConstraint1.tg[0].tpm";
connectAttr "kneeAim.rp" "legIk|legIk_poleVectorConstraint1.tg[0].trp";
connectAttr "kneeAim.rpt" "legIk|legIk_poleVectorConstraint1.tg[0].trt";
connectAttr "kneeAim.t" "legIk|legIk_poleVectorConstraint1.tg[0].tt";
connectAttr "knee|effector1.hp" "legIk.hee";
connectAttr "layerManager.dli[0]" "defaultLayer.id";
connectAttr "legIk.pim" "legIk|legIk_pointConstraint1.cpim";
connectAttr "legIk.pim" "legIk|legIk_poleVectorConstraint1.cpim";
connectAttr "legIk.ro" "legIk|legIk_pointConstraint1.cro";
connectAttr "legIk.ro" "legIk|legIk_poleVectorConstraint1.cro";
connectAttr "legIk.rp" "legIk|legIk_pointConstraint1.crp";
connectAttr "legIk.rpt" "legIk|legIk_pointConstraint1.crt";
connectAttr "legIk|legIk_pointConstraint1.ctx" "legIk.tx";
connectAttr "legIk|legIk_pointConstraint1.cty" "legIk.ty";
connectAttr "legIk|legIk_pointConstraint1.ctz" "legIk.tz";
connectAttr "legIk|legIk_pointConstraint1.w0" "legIk|legIk_pointConstraint1.tg[0].tw";
connectAttr "legIk|legIk_poleVectorConstraint1.ctx" "legIk.pvx";
connectAttr "legIk|legIk_poleVectorConstraint1.cty" "legIk.pvy";
connectAttr "legIk|legIk_poleVectorConstraint1.ctz" "legIk.pvz";
connectAttr "legIk|legIk_poleVectorConstraint1.w0" "legIk|legIk_poleVectorConstraint1.tg[0].tw";
connectAttr "makeNurbCircle1.outputCurve" "footCtlShape.create";
connectAttr "makeNurbCircle2.outputCurve" "hipCtlShape.create";
connectAttr "renderLayerManager.rlmi[0]" "defaultRenderLayer.rlid";
connectAttr "defaultRenderLayer.msg" ":defaultRenderingList1.r" -na;
connectAttr "ikRPsolver.msg" ":ikSystem.sol" -na;
// End of .a_leg_with_controls.ma.tmp
