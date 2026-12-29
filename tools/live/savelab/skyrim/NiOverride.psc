Scriptname NiOverride Hidden
{What StromaTour.psc calls of RaceMenu's script, for the compiler only: the mod brings the script itself.}

int Function GetScriptVersion() native global
Function AddNodeTransformScale(ObjectReference akRef, bool firstPerson, bool isFemale, string nodeName, string modKey, float scale) native global
bool Function RemoveNodeTransformScale(ObjectReference akRef, bool firstPerson, bool isFemale, string nodeName, string modKey) native global
Function UpdateNodeTransform(ObjectReference akRef, bool firstPerson, bool isFemale, string nodeName) native global
Function SetBodyMorph(ObjectReference akRef, string morphName, string modKey, float value) native global
Function UpdateModelWeight(ObjectReference akRef) native global
